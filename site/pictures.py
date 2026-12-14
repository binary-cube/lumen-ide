#!/usr/bin/env python3
"""The site's pictures, made anew (Python, and Pillow to write them small).

Every picture is a named scene of `pictures.json`: a demo project (`demos/`: a small store, or the
`project` it names) with a file open and the app's snapshot variables that bring the screen (see
`crates/app/app/src/snapshot/mod.rs`). Nothing is drawn or cut by hand, and nothing of the
user's is read or written: the project, its Git history and `HOME` are made in a scratch
folder, in English, in both themes.

    python3 site/pictures.py                  every picture, into docs/screenshots
    python3 site/pictures.py editor git-log   those pictures
    python3 site/pictures.py --out DIR …      into another folder (a preview)
    python3 site/pictures.py --theme dark …   in one theme only
    python3 site/pictures.py --from FILE …    the scenes of another list (to try them)
    python3 site/pictures.py --list           their names

A picture is `<name>-dark.webp` and `<name>-light.webp`, 1600 pixels wide (sharp on a dense
screen at the width a page gives it, 45 to 75 KB each instead of a PNG's 300 to 500). One
marked `"large": true` (shown as wide as the page) has its 3200 pixels too: `…@2x.webp`.
"""

import getpass
import gzip
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import uuid
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
DEMOS = SITE / "demos"
DEMO = DEMOS / "store"
OUT = ROOT / "docs" / "screenshots"
# The demo projects' folders: what the window's title and the tree show.
PROJECTS = {"store": "pixel-store", "laravel": "book-club", "symfony": "news-desk"}
# The window, in logical pixels: twice as many in the picture. A page's section shows its
# picture small, so it's taken in a smaller window: its text stays readable.
SIZE = "1280x800"
LARGE = "1600x1000"
# The width kept, and the quality: text stays clean, no halo around the letters.
WIDTH = 1600
QUALITY = 88
# The width of the one a menu shows.
SMALL = 800
THEMES = {"dark": "default-dark", "light": "default-light"}
# How many are made at once: each is a run of the app.
AT_ONCE = 4
# Where the demo's requests go as written in `demos/store/http/store.http`: replaced by the address of
# the API served here, so a picture never asks anything of a program of the machine's own.
API = "http://localhost:8080/api"

ANA = ("Ana Pop", "ana@example.com")
LUCAS = ("Lucas Meyer", "lucas@example.com")
NINA = ("Nina Costa", "nina@example.com")

# The demo's history, oldest first: (days ago, hour, author, message, what it brings). What it
# brings is the files as they are in the demo; a (file, now, before) tuple is a file as it
# was: `now` replaced by `before`. `("branch", name)`, `("checkout", name)`, `("merge", …)`
# are Git's.
HISTORY = [
    (46, 9, ANA, "Start the store: composer, the folders, the editor's settings",
     ["composer.json", ".gitignore", ".env.example"]),
    (45, 11, ANA, "Money: amounts in cents, never floats", ["src/Money.php"]),
    (43, 10, LUCAS, "Catalog: products and their repository", ["src/Catalog"]),
    (41, 15, LUCAS, "Database: the schema, with its keys and indexes", ["database/schema.sql"]),
    (38, 10, ANA, "Cart: add and remove products, the subtotal", ["src/Cart"]),
    ("checkout", "feature/discounts"),
    (34, 9, NINA, "Pricing: a discount is a rule of its own", ["src/Pricing/Discount.php", "src/Pricing/PercentOff.php"]),
    (33, 14, NINA, "Pricing: the third one is free", ["src/Pricing/ThirdOneFree.php"]),
    ("checkout", "main"),
    (32, 10, LUCAS, "Storefront: the product page and its styles", ["public", "package.json"]),
    ("checkout", "feature/discounts"),
    (31, 16, NINA, "Pricing: the best discount wins, they don't add up",
     [("src/Pricing/PriceCalculator.php", "50_00", "75_00"), "tests"]),
    ("checkout", "main"),
    ("merge", 30, 10, ANA, "feature/discounts", "Merge the discounts"),
    (26, 11, LUCAS, "Storefront: the cart kept between visits", ["assets/api.ts", "assets/cart.ts"]),
    (21, 9, ANA, "Orders: a status that knows when it's final", ["src/Order/Order.php", "src/Order/OrderStatus.php"]),
    (17, 13, NINA, "Run it all with Docker", ["Dockerfile", "compose.yaml"]),
    ("checkout", "feature/checkout"),
    (12, 10, ANA, "Checkout: a cart becomes a paid order", ["src/Order/Checkout.php"]),
    (11, 15, ANA, "HTTP: requests to try the API with", ["http"]),
    ("checkout", "main"),
    (10, 9, LUCAS, "Reports: the best customers of the last 90 days", ["database/reports"]),
    ("merge", 8, 11, ANA, "feature/checkout", "Merge the checkout"),
    (6, 10, NINA, "Docs: how prices are worked out, the checkout's diagram", ["docs", "README.md"]),
    (4, 16, LUCAS, "Tools: the suppliers' price lists, the thumbnails", ["tools", "scripts"]),
    (2, 11, NINA, "Free shipping from 50 €, not 75", ["src/Pricing/PriceCalculator.php"]),
    (1, 14, LUCAS, "Storefront: product cards in React", ["assets"]),
]

# What is changed and not committed yet (the gutter, the commit window).
UNCOMMITTED = [
    ("src/Pricing/PriceCalculator.php", "The best discount for this cart: they don't add up.",
     "The best discount for this cart: only one is ever taken."),
    ("src/Cart/Cart.php", "    public function isEmpty(): bool",
     "    public function has(Product $product): bool\n    {\n"
     "        return isset($this->items[$product->sku]);\n    }\n\n"
     "    public function isEmpty(): bool"),
]


def brand(key):
    """The app's names, as `brand.toml` has them."""
    return re.search(rf'(?m)^{key} *= *"([^"]+)"', (ROOT / "brand.toml").read_text(encoding="utf-8"))[1]


def run(*args, cwd=None, env=None):
    subprocess.run(args, cwd=cwd, env=env, check=True, stdout=subprocess.DEVNULL)


def git_env(home, author=ANA, when=None):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(HOME=str(home), GIT_CONFIG_NOSYSTEM="1")
    for who in ("AUTHOR", "COMMITTER"):
        env[f"GIT_{who}_NAME"], env[f"GIT_{who}_EMAIL"] = author
        if when:
            env[f"GIT_{who}_DATE"] = when.isoformat()
    return env


def copy(source, target):
    if source.is_dir():
        shutil.copytree(source, target, dirs_exist_ok=True)
    else:
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)


def demo(project, home, api):
    """The demo project in `project`, with its history and its changes not committed; its
    requests ask `api`."""
    today = datetime.now(timezone.utc).replace(minute=12, second=0, microsecond=0)
    project.mkdir(parents=True)
    plain = git_env(home)
    run("git", "init", "-q", "-b", "main", cwd=project, env=plain)
    branches = {"main"}

    def at(days, hour):
        return (today - timedelta(days=days)).replace(hour=hour)

    for step in HISTORY:
        if step[0] == "checkout":
            fresh = [] if step[1] in branches else ["-b"]
            branches.add(step[1])
            run("git", "checkout", "-q", *fresh, step[1], cwd=project, env=plain)
        elif step[0] == "merge":
            _, days, hour, author, branch, message = step
            run("git", "merge", "-q", "--no-ff", "-m", message, branch, cwd=project,
                env=git_env(home, author, at(days, hour)))
        else:
            days, hour, author, message, brings = step
            for item in brings:
                path, *was = (item,) if isinstance(item, str) else item
                copy(DEMO / path, project / path)
                if was:
                    replace(project / path, *was)
                if path == "http":
                    replace(project / "http/store.http", API, api)
            run("git", "add", "-A", cwd=project, env=plain)
            run("git", "commit", "-q", "-m", message, cwd=project,
                env=git_env(home, author, at(days, hour)))
    run("git", "tag", "v1.0.0", "HEAD~3", cwd=project, env=plain)
    missing = [str(p.relative_to(DEMO)) for p in DEMO.rglob("*")
               if p.is_file() and p.name != ".DS_Store" and not (project / p.relative_to(DEMO)).exists()]
    if missing:
        sys.exit(f"in no commit of the demo's history: {', '.join(missing)}")
    for path, now, then in UNCOMMITTED:
        replace(project / path, now, then)
    # The local environment, as a developer would have it: not in Git.
    env = (project / ".env.example").read_text(encoding="utf-8")
    (project / ".env").write_text(
        env.replace("PAYMENT_API_KEY=", "PAYMENT_API_KEY=demo_key_0000")
        .replace("change-me", "store"), encoding="utf-8")


def small_demo(name, project, home):
    """A demo of one commit (a framework's)."""
    shutil.copytree(DEMOS / name, project)
    run("git", "init", "-q", "-b", "main", cwd=project, env=git_env(home))
    run("git", "add", "-A", cwd=project, env=git_env(home))
    run("git", "commit", "-q", "-m", "First version", cwd=project, env=git_env(home))


# A file's earlier versions: (minutes ago, what was otherwise then).
VERSIONS = [(3, None), (26, ("only one is ever taken", "they don't add up")), (64, ("4_90", "5_90")), (60 * 20, ("50_00", "60_00")), (60 * 27, ("50_00", "75_00"))]


def history(project, path, folder):
    """`path`'s local history in `folder`, as the editor keeps it: a version a file."""
    def fnv(data):
        h = 0xCBF29CE484222325
        for byte in data:
            h = ((h ^ byte) * 0x100000001B3) % 2 ** 64
        return h

    kept = folder / f"{fnv(path.encode()):016x}"
    kept.mkdir(parents=True)
    (kept / "path").write_text(path, encoding="utf-8")
    text = (project / path).read_text(encoding="utf-8")
    now = datetime.now(timezone.utc).timestamp()
    for minutes, was in VERSIONS:
        then = (text.replace(*was) if was else text).encode()
        at = int((now - minutes * 60) * 1000)
        (kept / f"{at}-s-{fnv(then):016x}-{len(then)}.gz").write_bytes(gzip.compress(then))


def replace(path, now, then):
    text = path.read_text(encoding="utf-8")
    if text.count(now) != 1:
        sys.exit(f"the demo's {path.name} holds {text.count(now)} times: {now}")
    path.write_text(text.replace(now, then), encoding="utf-8")


def sessions(project, home):
    """The agents' sessions of the project: made up, each last active at another time."""
    real = project.resolve()
    folder = home / ".claude" / "projects" / "".join(c if c.isascii() and c.isalnum() else "-" for c in str(real))
    folder.mkdir(parents=True, exist_ok=True)
    now = datetime.now(timezone.utc)
    for i, (minutes, title, asked) in enumerate([
        (4, "Free shipping above 50 €", "Orders from 50 € should ship for free"),
        (95, "Explain how the discounts are chosen", "How does PriceCalculator choose a discount?"),
        (26 * 60, "Tests for the cart", "Write PHPUnit tests for Cart::add and Cart::remove"),
        (3 * 24 * 60, "Product cards as React components", "Turn the product list into a component"),
        (5 * 24 * 60, "Index for the orders report", "The best customers report is slow"),
        (12 * 24 * 60, "Dockerfile with a build stage", "Build the assets in the image"),
    ], 1):
        id = f"0000000{i}-1111-4222-8333-44445555666{i}"
        when = now - timedelta(minutes=minutes)
        lines = [
            {"type": "user", "sessionId": id, "cwd": str(real), "timestamp": when.isoformat(),
             "message": {"role": "user", "content": asked}},
            {"type": "ai-title", "aiTitle": title, "sessionId": id},
        ]
        file = folder / f"{id}.jsonl"
        file.write_text("".join(json.dumps(line) + "\n" for line in lines), encoding="utf-8")
        os.utime(file, (when.timestamp(), when.timestamp()))


# The notes: (folder, title, color, labels, pinned, text).
LABELS = {"release": "#22c55e", "idea": "#a855f7", "bug": "#ef4444"}
NOTES = [
    (None, "Release 1.1", "green", ["release"], True, """# Release 1.1

What has to be ready before we ship:

- [x] Free shipping from 50 €
- [x] The best discount wins
- [ ] Gift cards
- [ ] The orders report under a second

## Check by hand

1. A cart with **three cables**: the third one is free
2. An order just under 50 €: shipping is added

> The price list changes on the 1st: import it the evening before.

See `src/Pricing/PriceCalculator.php`.
"""),
    (None, "Checkout: what customers said", "yellow", ["idea"], False, "# Checkout\n\n- The total should show the discount\n- Ask for the address last\n"),
    ("Meetings", "Suppliers call", "blue", [], False, "# Suppliers call\n\nNew price lists as CSV, every month.\n"),
    ("Meetings", "Sprint planning", None, ["release"], False, "# Sprint planning\n\nGift cards first.\n"),
    ("Ideas", "Wish lists", "purple", ["idea"], False, "# Wish lists\n\nA cart that is kept for later.\n"),
    ("Ideas", "Slow orders report", "red", ["bug"], False, "# Slow orders report\n\nAn index on `orders (status, placed_at)`.\n"),
]


def notes(project):
    """The project's notes, in the folder where the editor keeps them."""
    root = project / brand("project_dir") / "notes"
    made = iter(range(1, 1000))

    def identity():
        return str(uuid.UUID(int=(next(made) << 64) | 0x4000_8000_0000_0000_0000, version=4))

    labels = {name: identity() for name in LABELS}
    folders, entries, pinned = {}, [], []
    now = datetime.now(timezone.utc)
    for i, (folder, title, color, tags, pin, text) in enumerate(NOTES):
        if folder and folder not in folders:
            folders[folder] = identity()
            entries.append(f'[[entries]]\nkind = "folder"\nid = "{folders[folder]}"\nname = "{folder}"\n')
        note = identity()
        parent = f'parent = "{folders[folder]}"\n' if folder else ""
        entries.append(f'[[entries]]\nkind = "note"\nid = "{note}"\n{parent}')
        if pin:
            pinned.append(note)
        when = int((now - timedelta(hours=5 + i * 30)).timestamp() * 1000)
        pages = root / note / "pages"
        pages.mkdir(parents=True)
        (pages / "index.md").write_text(text, encoding="utf-8")
        (root / note / "note.toml").write_text(
            f'title = {json.dumps(title, ensure_ascii=False)}\n'
            + (f'color = "{color}"\n' if color else "")
            + f'labels = {json.dumps([labels[t] for t in tags])}\nmain = "index.md"\n'
            + f'created = {when}\nupdated = {when}\n', encoding="utf-8")
    (root / "notebook.toml").write_text(
        f"version = 1\npinned = {json.dumps(pinned)}\n"
        + "".join(f'[[labels]]\nid = "{labels[n]}"\nname = "{n}"\ncolor = "{c}"\n' for n, c in LABELS.items())
        + "".join(entries), encoding="utf-8")


class Store(BaseHTTPRequestHandler):
    """The demo's API, on this machine only: what the HTTP client's pictures are answered."""

    PRODUCTS = [
        {"sku": "KB-01", "title": "Mechanical keyboard", "price": 8990, "stock": 14},
        {"sku": "MS-02", "title": "Wireless mouse", "price": 2950, "stock": 40},
        {"sku": "MN-27", "title": "Monitor 27\"", "price": 31900, "stock": 6},
        {"sku": "DK-04", "title": "Docking station", "price": 14900, "stock": 11},
        {"sku": "CB-10", "title": "USB-C cable", "price": 999, "stock": 120},
    ]

    def do_GET(self):
        body = json.dumps({"products": self.PRODUCTS, "total": len(self.PRODUCTS)}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Cache-Control", "max-age=60")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    do_POST = do_GET

    def log_message(self, *_):
        pass


def serve():
    """The demo's API running on a free port of this machine: its address."""
    server = ThreadingHTTPServer(("127.0.0.1", 0), Store)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{server.server_port}/api"


def binary():
    """The app built with its snapshots (never in the builds handed out)."""
    cargo = shutil.which("cargo") or str(Path.home() / ".cargo" / "bin" / "cargo")
    run(cargo, "build", "--quiet", "-p", "app", "--features", "snapshot", cwd=ROOT)
    return ROOT / "target" / "debug" / brand("id")


def take(app, picture, theme, out, work):
    """One picture in one theme; what went wrong, or `None`."""
    # A project and a home of its own: what a scene writes never shows in another.
    run_in = work / f"{picture['name']}-{theme}"
    name = PROJECTS[picture.get("project", "store")]
    project, home = run_in / name, run_in / "home"
    shutil.copytree(work / "made" / name, project)
    # Files of the repository put in the project for this picture (an image to look at).
    for to, source in picture.get("adds", {}).items():
        copy(ROOT / source, project / to)
    if "$history" in str(picture["scene"]):
        history(project, picture["file"], run_in / "history")
    home.mkdir(parents=True)
    # The scenes' own files (a sample database) under the project, so no path of the
    # machine is ever shown.
    if picture.get("settings"):
        config = home / ".config" / brand("id") / "settings.toml"
        config.parent.mkdir(parents=True)
        config.write_text(picture["settings"], encoding="utf-8")
    temporary = project / "var"
    temporary.mkdir()
    sessions(project, home)
    notes(project)
    # A prompt of its own: never the machine's or the user's name.
    (home / ".zshrc").write_text("PROMPT='%F{cyan}%1~%f %# '\n", encoding="utf-8")
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("EDITOR_", "GIT_")) and k not in ("CLICOLOR", "LSCOLORS", "LS_COLORS")}
    env.update(HOME=str(home), TMPDIR=str(temporary), EDITOR_LANG="en",
               EDITOR_SNAPSHOT_THEME=THEMES[theme], EDITOR_SNAPSHOT_SIZE=LARGE if picture.get("large") else SIZE, EDITOR_SNAPSHOT_ACCESS="1")
    for name, value in picture.get("scene", {}).items():
        env[name if name.startswith("EDITOR_") else f"EDITOR_SNAPSHOT_{name}"] = \
            value.replace("$project", str(project)).replace("$history", str(run_in / "history"))
    target = run_in / "picture.png"
    done = subprocess.run([app, "--snapshot", target, project, project / picture["file"]],
                          env=env, capture_output=True, text=True)
    # Everything written in the picture, as a screen reader reads it: nothing of the machine's.
    told = target.with_suffix(".access.txt")
    text = told.read_text(encoding="utf-8") if told.exists() else ""
    shown = [w for w in private() if re.search(rf"(?<!\w){re.escape(w)}(?!\w)", text, re.I)]
    if shown:
        shutil.rmtree(run_in, ignore_errors=True)
        return [f"not kept: it shows {', '.join(shown)}"]
    if target.exists():
        save(target, str(out / f"{picture['name']}-{theme}"), picture.get("large"), picture["name"] in heroes())
    # A step that couldn't be done (no such command, a file not opened) is in the app's log.
    said = [json.loads(line) for log in home.rglob("app-*.jsonl")
            for line in log.read_text(encoding="utf-8").splitlines() if line.startswith("{")]
    shutil.rmtree(run_in, ignore_errors=True)
    if done.returncode:
        return done.stderr.strip().splitlines()[-1:] or ["failed"]
    return [f"{e['msg']} {e.get('fields', '')}" for e in said if e["level"] == "ERROR"] or None


def heroes():
    """The pages' main pictures: shown where a link to the page is shared."""
    return {json.loads(page.read_text(encoding="utf-8")).get("image") for page in (SITE / "pages").glob("*.json")}


def private():
    """What no picture may show: the user's name, the machine's, their folders."""
    names = [getpass.getuser(), socket.gethostname().split(".")[0]]
    return [n for n in names if len(n) > 3] + [str(Path.home()), "/private/var", "/var/folders"]


def save(png, name, large, share):
    """The picture `png` as the site's files `name`….webp; `share`: and as a page's card."""
    from PIL import Image
    whole = Image.open(png).convert("RGB")
    height = round(whole.height * WIDTH / whole.width)
    whole.resize((WIDTH, height), Image.LANCZOS).save(f"{name}.webp", quality=QUALITY, method=6)
    # The menus' one: small, so it's there before the pointer is.
    if share:
        whole.resize((SMALL, round(whole.height * SMALL / whole.width)), Image.LANCZOS).save(f"{name}-small.webp", quality=80, method=6)
    if large:
        whole.save(f"{name}@2x.webp", lossless=True, method=6)
    # What a link to its page shows where it's shared (a JPEG: read everywhere).
    if name.endswith("-dark") and share:
        small = whole.resize((1200, round(whole.height * 1200 / whole.width)), Image.LANCZOS)
        small.crop((0, 0, 1200, 630)).save(f"{name[:-5]}-share.jpg", quality=82, optimize=True)


def taken(args, name, default=None):
    """The value after the option `name`, taken out of `args`."""
    if name not in args:
        return default
    at = args.index(name)
    if at + 1 == len(args):
        sys.exit(f"{name} needs a value")
    value = args[at + 1]
    del args[at:at + 2]
    return value


def main():
    args = sys.argv[1:]
    out = Path(taken(args, "--out", OUT)).resolve()
    themes = [taken(args, "--theme")] if "--theme" in args else list(THEMES)
    pictures = json.loads(Path(taken(args, "--from", SITE / "pictures.json")).read_text(encoding="utf-8"))
    if "--list" in args:
        print("\n".join(p["name"] for p in pictures))
        return
    unknown = set(args) - {p["name"] for p in pictures}
    if unknown:
        sys.exit(f"no such picture: {', '.join(sorted(unknown))}")
    try:
        import PIL  # noqa: F401
    except ImportError:
        sys.exit("Pillow writes the pictures: python3 -m pip install Pillow")
    out.mkdir(parents=True, exist_ok=True)
    app = binary()
    api = serve()
    asked = [(p, theme) for p in pictures if not args or p["name"] in args for theme in themes]
    failed = 0
    with tempfile.TemporaryDirectory(prefix="site-pictures-") as folder, ThreadPoolExecutor(AT_ONCE) as pool:
        work = Path(folder).resolve()
        (work / "made" / "home").mkdir(parents=True)
        demo(work / "made" / PROJECTS["store"], work / "made" / "home", api)
        for name in ("laravel", "symfony"):
            small_demo(name, work / "made" / PROJECTS[name], work / "made" / "home")
        answers = pool.map(lambda a: take(app, *a, out, work), asked)
        for (picture, theme), wrong in zip(asked, answers):
            print(f"{'FAILED' if wrong else 'ok':7} {picture['name']} ({theme})", flush=True)
            for line in wrong or []:
                print(f"        {line}")
            failed += bool(wrong)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
