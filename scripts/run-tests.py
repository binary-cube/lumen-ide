#!/usr/bin/env python3
"""The workspace's test binaries run side by side (check.sh's `tests`).

`cargo test` runs its binaries one after another: ~180 of them here, most done in well under
a second, so the cores wait. check.sh builds them as cargo does (`cargo test --no-run`, the
same units, nothing more on disk) and saves cargo's JSON lines; this reads the binaries from
them and runs a few at a time, each as cargo would (from its package's folder, with
`CARGO_MANIFEST_DIR` and the package's variables). Each binary's tests still run in parallel
inside it; a binary's output is printed only when it fails.

Cargo is never started from here: macOS's `/usr/bin/python3` adds `SDKROOT` and `CPATH` to
its environment, and C build scripts (ring, sqlite, tree-sitter) watching them would run
again, rebuilding everything above them, at every check.

    run-tests.py UNITS_JSON

Each binary gets a temporary folder of its own, empty (`TMPDIR`, `TEMP`, `TMP`: what
`std::env::temp_dir()` reads), removed once the run ends: nothing is left in the system's,
and no test reads a folder grown huge (a `git` finding its own folder reads its parent entry
by entry: with a quarter of a million left there, a test took seconds for a command of
milliseconds). It's short and outside the repository (`/tmp/et-<run>/<n>`; the system's
temporary folder on Windows): a test's socket path stays under its system's limit, and a
test's "project without a repository" isn't inside this one.

The slowest binaries start first (as long as the last run took them, kept in
`target/checks/test-times.json`): the app's, a quarter of a minute alone, no longer starts
behind a hundred short ones.

EDITOR_TEST_JOBS: binaries at once (default: a third of the cores, at least 2).
"""

import json
import os
import re
import shutil
import subprocess
import tempfile
import sys
import time
from concurrent.futures import ThreadPoolExecutor


def jobs():
    wanted = os.environ.get("EDITOR_TEST_JOBS", "")
    if wanted.isdigit() and int(wanted) > 0:
        return int(wanted)
    return max(2, (os.cpu_count() or 4) // 3)


def package_name(manifest):
    """The package's name, as its manifest says it (a folder's name may be many packages')."""
    with open(manifest) as text:
        for line in text:
            if line.startswith("name"):
                return line.split("=", 1)[1].strip().strip('"')
    return os.path.basename(os.path.dirname(manifest))


def built(units_path):
    """The test binaries cargo built: (executable, package folder, package name, version)."""
    found = []
    with open(units_path) as units:
        for line in units:
            msg = json.loads(line)
            if msg.get("reason") != "compiler-artifact" or not msg.get("executable"):
                continue
            if not msg.get("profile", {}).get("test"):
                continue
            folder = os.path.dirname(msg["manifest_path"])
            # package_id: "path+file:///…/name#version" or "…#name@version"
            pid = msg["package_id"].rsplit("#", 1)[-1]
            name, _, version = pid.partition("@")
            if not version:
                name, version = package_name(msg["manifest_path"]), pid
            found.append((msg["executable"], folder, name, version))
    return found


# How long each binary took last time (by its target's name: its file name changes with
# each build), for the slowest to start first.
TIMES = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                     "target", "checks", "test-times.json")


def target_of(exe):
    """A binary's target, without the hash its file name carries."""
    return os.path.basename(exe).rsplit("-", 1)[0]


def last_times():
    try:
        with open(TIMES) as saved:
            return json.load(saved)
    except (OSError, ValueError):
        return {}


# The run's temporary folders: one per binary under it (numbered: short paths), all removed
# at the end.
TEMP_ROOT = os.path.join("/tmp" if os.path.isdir("/tmp") else tempfile.gettempdir(),
                         f"et-{os.getpid()}")


def run(numbered):
    number, binary = numbered
    exe, folder, name, version = binary
    temp = os.path.join(TEMP_ROOT, str(number))
    os.makedirs(temp, exist_ok=True)
    env = dict(os.environ, CARGO_MANIFEST_DIR=folder, CARGO_PKG_NAME=name,
               CARGO_PKG_VERSION=version, CARGO_CRATE_NAME=name.replace("-", "_"),
               TMPDIR=temp, TEMP=temp, TMP=temp)
    start = time.monotonic()
    done = subprocess.run([exe, "-q"], cwd=folder, env=env, capture_output=True, text=True)
    return binary, done, time.monotonic() - start, left_behind(temp)


def left_behind(temp):
    """What a binary's tests left in its temporary folder: their names, a number's or an id's
    tail cut (`no-git-<id>` → `no-git`), counted."""
    try:
        names = os.listdir(temp)
    except OSError:
        return {}
    kinds = {}
    # A test process's own folders (`kernel::scratch::for_process`): shared by its tests,
    # swept by a later run.
    names = [n for n in names if not re.fullmatch(r"tests-[0-9]+", n)]
    for entry in names:
        kind = re.sub(r"[-_.]?([0-9a-f]{6,}|[0-9]+)([-_.].*)?$", "", entry) or entry
        kinds[kind] = kinds.get(kind, 0) + 1
    return kinds


LEFTOVERS = os.path.join(os.path.dirname(TIMES), "leftovers.txt")


def report_leftovers(leftovers):
    lines = [f"{name}: " + ", ".join(f"{kind} ×{n}" for kind, n in sorted(kinds.items()))
             for name, kinds in sorted(leftovers)]
    try:
        with open(LEFTOVERS, "w") as written:
            written.write("\n".join(lines) + ("\n" if lines else ""))
    except OSError:
        pass
    if lines:
        print(f"left in temporary folders: {len(lines)} test binaries (see {LEFTOVERS})")


def label(exe, package):
    """A binary as the slowest are listed: its package, and its target when it's another
    (an integration test: `db-mysql/matrix`)."""
    target = os.path.basename(exe).rsplit("-", 1)[0]
    return package if target == package.replace("-", "_") else f"{package}/{target}"


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: run-tests.py UNITS_JSON")
    binaries = built(sys.argv[1])
    # The slowest first (one never seen: as if slow, to learn its time).
    times = last_times()
    binaries.sort(key=lambda b: -times.get(target_of(b[0]), 1e9))
    failed = []
    took = []
    took_by_exe = []
    leftovers = []
    start = time.monotonic()
    with ThreadPoolExecutor(max_workers=jobs()) as pool:
        for (exe, folder, name, _), done, seconds, left in pool.map(run, enumerate(binaries)):
            if left:
                leftovers.append((label(exe, name), left))
            took.append((seconds, label(exe, name)))
            took_by_exe.append((seconds, exe))
            if done.returncode != 0:
                failed.append(exe)
                print(f"---- {os.path.relpath(exe)} ({os.path.relpath(folder)}) failed", flush=True)
                print(done.stdout + done.stderr, flush=True)
    shutil.rmtree(TEMP_ROOT, ignore_errors=True)
    times.update({target_of(exe): round(seconds, 2) for seconds, exe in took_by_exe})
    try:
        os.makedirs(os.path.dirname(TIMES), exist_ok=True)
        with open(TIMES, "w") as saved:
            json.dump(times, saved)
    except OSError:
        pass
    print(f"{len(binaries)} test binaries in {time.monotonic() - start:.0f} s, {len(failed)} failed")
    # The slowest: where a slow check's time went.
    slowest = ", ".join(f"{name} {seconds:.1f} s" for seconds, name in sorted(took, reverse=True)[:6])
    print(f"slowest: {slowest}")
    # What tests left in their temporary folders (removed here, but left for good when the
    # tests run outside the gate): a test removes what it makes.
    report_leftovers(leftovers)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
