#!/usr/bin/env bash
# The checks before a commit, run in parallel (each in its own job; the clippy ones in their
# own target dirs, so nothing waits on another's lock — only metadata: small):
#
#   ./scripts/check.sh            fmt, then clippy (host), clippy (Windows), clippy (Linux),
#                                 tests, check-deps, the site's pages, and the web engine's
#                                 host (`web-host/`, a project of its own)
#   ./scripts/check.sh -p a -p b  the same, the tests on those packages only
#
# The site (site/): its pages built aside and checked — every module on a page, the pictures and
# links there, the titles and descriptions as a search engine shows them.
#
# The web engine's host: its formatting always checked (never rewritten here: it's built by
# its own workflow); its clippy only where a CEF is already on the machine (`CEF_PATH`, or
# cef-rs's usual folder `~/.local/share/cef`), since building it downloads CEF otherwise.
# Without one, the clippy says "skipped" and the check still passes.
#
# First, what the last full check didn't use goes from target/ (scripts/sweep.sh); each job
# saves which units it used (cargo's JSON messages, under target/.sweep/run), recorded
# once a full check passed. The clippy jobs build without incremental caches (each change
# is checked once there: they'd only take room).
#
# Clippy for Windows and for Linux look only at the crates with code or dependencies of their own for a
# platform (`cfg(windows)`, `cfg(unix)`, `[target.…]`), found anew each run: the rest is the
# same code on every system, already checked by the host's clippy.
#
# Each job's output goes to target/checks/<job>.log; the end shows which passed.
# Windows clippy needs the target x86_64-pc-windows-gnu and MinGW-w64 (see build.sh).
# Linux clippy needs the target x86_64-unknown-linux-gnu and no C compiler (scripts/stub-cc.sh
# stands for it: nothing is linked); without the target it says "skipped", and on Linux the
# host's is the same check.

set -uo pipefail
# The tools where they're installed, when the shell didn't put them on the path: cargo,
# and MinGW-w64 for Windows' clippy (Homebrew's folder on macOS).
for tools in "$HOME/.cargo/bin" /opt/homebrew/bin /usr/local/bin; do
    [ -d "$tools" ] && case ":$PATH:" in *":$tools:"*) ;; *) PATH="$PATH:$tools" ;; esac
done

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LOGS="$ROOT/target/checks"
mkdir -p "$LOGS"
cd "$ROOT"

# `-p a -p b`: what the tests look at (default: everything).
# The whole workspace's tests include the snapshots' (the app's `snapshot` feature).
SCOPE=("--workspace" "--features" "app/snapshot")
if [ "$#" -gt 0 ]; then
    SCOPE=("$@")
fi

# target/ kept small (see sweep.sh); this check begun.
"$ROOT/scripts/sweep.sh"
RUN="$ROOT/target/.sweep/run"
FULL=1
[ "$#" -gt 0 ] && FULL=0

cargo fmt --all || { echo "fmt failed"; exit 1; }

# The crates with platform-specific code or dependencies.
PLATFORM=()
# Their tests too: a test using a function of one system only fails to build on the other.
# Any `cfg` naming a system, however nested (`cfg(not(target_os = "macos"))`, `cfg(any(…))`).
for dir in $( (grep -rlE 'cfg!?\(([a-z_]+\()*(windows|unix|target_os|target_family)' crates --include='*.rs' \
        | sed -E 's#(crates/([^/]+/)*[^/]+)/(src|tests)/.*#\1#';
    grep -rl '^\[target\.' crates --include=Cargo.toml | xargs -n1 dirname) | sort -u); do
    name=$(grep -m1 '^name' "$dir/Cargo.toml" | sed -E 's/name = "(.*)"/\1/')
    PLATFORM+=("-p" "$name")
done

# Each job with how long it took (what to look at when the check gets slow).
run() {
    local name="$1"
    shift
    local start=$SECONDS
    if "$@" >"$LOGS/$name.log" 2>&1; then
        echo "ok      $name  ($((SECONDS - start)) s)"
    else
        echo "FAILED  $name  (target/checks/$name.log, $((SECONDS - start)) s)"
        return 1
    fi
}

clippy_clean() {
    # Clippy's warnings count as failures; a dependency's build script output (a C
    # compiler's notes: `warning: crate@1.2.3: …`) doesn't. Cargo failing (an error, a
    # build script that couldn't run) fails it too: its status is kept, never lost in a pipe.
    local out="$1"
    shift
    "$@" >"$out.raw" 2>&1
    local status=$?
    grep -E "^(warning|error)" "$out.raw" \
        | grep -vE "^warning: [A-Za-z0-9_-]+@[0-9][^ ]*: " && return 1
    return "$status"
}

# Cargo's messages, rendered as usual for the log; its JSON lines (the units built or
# found fresh) to `$1`, for sweep.sh.
units_to() {
    awk -v out="$1" '/^\{"reason":/ { print > out; next } { print; fflush() }'
}

# The app with its snapshots too (the `snapshot` feature, only in the builds that render
# them): after the rest, in the same target dir (only the app is built again). Then the app
# with no module at all (modules.toml's features off): it builds, so it names none.
clippy_host() {
    export CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$ROOT/target/check-host"
    cargo clippy --workspace --all-targets --message-format=json-render-diagnostics \
        >"$RUN/clippy-host.json" \
        && cargo clippy -p app --all-targets --features snapshot \
            --message-format=json-render-diagnostics >>"$RUN/clippy-host.json" \
        && cargo clippy -p app --bins --no-default-features \
            --message-format=json-render-diagnostics >>"$RUN/clippy-host.json"
}

clippy_windows() {
    CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$ROOT/target/check-windows" \
        cargo clippy "${PLATFORM[@]}" --all-targets --target x86_64-pc-windows-gnu \
        --message-format=json-render-diagnostics >"$RUN/clippy-windows.json"
}

# What only Linux builds (its window's frame, its accessibility, its dependencies): else a
# break there is first seen when a release is built.
LINUX=x86_64-unknown-linux-gnu
clippy_linux() {
    local stub="$ROOT/scripts/stub-cc.sh"
    CC_x86_64_unknown_linux_gnu="$stub" CXX_x86_64_unknown_linux_gnu="$stub" \
        AR_x86_64_unknown_linux_gnu="$stub" PKG_CONFIG_ALLOW_CROSS=1 \
        CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$ROOT/target/check-linux" \
        cargo clippy "${PLATFORM[@]}" --all-targets --target "$LINUX" \
        --message-format=json-render-diagnostics >"$RUN/clippy-linux.json"
}

# Whether Rust's library for Linux is here.
has_linux() {
    [ -d "$(rustc --print sysroot)/lib/rustlib/$LINUX/lib" ]
}

# The web engine's host: formatted as the workspace is (checked, not rewritten).
web_host_fmt() {
    cargo fmt --check --manifest-path "$ROOT/web-host/Cargo.toml"
}

# A CEF already on the machine, for the host's clippy: `CEF_PATH`, or cef-rs's usual folder.
# Empty when there's none.
local_cef() {
    local cef
    for cef in "${CEF_PATH:-}" "$HOME/.local/share/cef"; do
        if [ -n "$cef" ] && [ -d "$cef" ]; then
            echo "$cef"
            return
        fi
    done
}

# The host's clippy, from its folder (its `.cargo/config.toml`: its target dir, Linux's
# rpath), its lock as written.
web_host_clippy() {
    (cd "$ROOT/web-host" && CEF_PATH="$1" CARGO_INCREMENTAL=0 \
        cargo clippy --locked --all-targets)
}

# The test binaries built here (cargo's environment as every other job's), then run a few at
# a time (scripts/run-tests.py).
tests() {
    cargo test --no-run --message-format=json-render-diagnostics "${SCOPE[@]}" \
        | units_to "$RUN/tests.json" \
        && python3 "$ROOT/scripts/run-tests.py" "$RUN/tests.json"
}

# `cargo xtask check-deps`, its build's units seen too.
check_deps() {
    cargo run --quiet --message-format=json-render-diagnostics --package xtask -- check-deps \
        | units_to "$RUN/check-deps.json"
}

run clippy-host clippy_clean "$LOGS/clippy-host" clippy_host &
run clippy-windows clippy_clean "$LOGS/clippy-windows" clippy_windows &
if [ "$(uname)" != Linux ]; then
    if has_linux; then
        run clippy-linux clippy_clean "$LOGS/clippy-linux" clippy_linux &
    else
        echo "skipped clippy-linux  (rustup target add $LINUX to check it)"
    fi
fi
run tests tests &
run check-deps check_deps &
run web-host-fmt web_host_fmt &
run site python3 "$ROOT/site/build.py" --check &
CEF="$(local_cef)"
if [ -n "$CEF" ]; then
    run web-host-clippy clippy_clean "$LOGS/web-host-clippy" web_host_clippy "$CEF" &
else
    echo "skipped web-host-clippy  (no CEF here: set CEF_PATH to check it)"
fi

failed=0
for job in $(jobs -p); do
    wait "$job" || failed=1
done
# What a whole check used: what the next one keeps (see sweep.sh).
if [ "$failed" = 0 ] && [ "$FULL" = 1 ]; then
    "$ROOT/scripts/sweep.sh" --record
fi
exit "$failed"
