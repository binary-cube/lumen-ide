#!/usr/bin/env python3
"""The project's site, built (Python's standard library only).

Every page is the layout (`layout.html`: the head, the header, the footer) around its content:
the home's (`pages/index.html`), each feature's (`pages/<slug>.json`: a hero, sections, a few
questions, related pages, laid out alike here), the list of them all (`features/`, made from
them), a page for each group of them (`GROUP_PAGES`) and the changelog's (`CHANGELOG.md`, made into HTML). The menus, the footer, the paths to
a page and the sitemap come from the pages themselves, so a new page is a new JSON file:

- `group`, `nav`, `icon`, `card`: where it stands in the menus, its short name, its icon (one of
  the app's own), a line about it;
- `modules`: the app's modules it presents (`modules.toml`): `--check` fails on one that no
  page presents, so a new feature can't be left undocumented;
- `image`, and each section's: a picture of `pictures.json` (made by `pictures.py`), in the
  reader's theme, its text alternative written there;
- a section's `text` (paragraphs) and `code` (its `lang` and `text`): what its points can't say;
- `related`: the slugs of the pages to go on to;
- `shortcuts`: the page lists the shortcuts of `shortcuts.json`, their keys read from the app's
  own list (checked by its tests), so they're never out of date.

    python3 site/build.py <out>     the site, its styles then compiled by Tailwind
                                    (`-i site/styles.css -o <out>/site.css`)
    python3 site/build.py --check   nothing written: the pages' rules checked (the gate's)
"""

import html
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
BASE = "https://binary-cube.github.io/lumen-ide/"
PAGES = SITE / "pages"
SHORTCUTS = SITE / "shortcuts.json"
SHOTS = ROOT / "docs" / "screenshots"
# The app's shortcuts by command, kept true by its own test.
KEYMAP = ROOT / "crates" / "app" / "app" / "tests" / "unit" / "keymaps.golden"
ICONS = ROOT / "crates" / "platform" / "ui" / "render" / "icons" / "svg"

# The menus' groups, in order: (id, name, what it holds).
GROUPS = [
    ("code", "Code", "Languages, completion, navigation and refactoring."),
    ("data", "Data and web", "Databases, requests, pages and diagrams beside the code."),
    ("project", "Project", "Git, agents, notes, servers: what surrounds the code."),
    ("app", "The editor", "How it looks, what it costs, what it keeps to itself."),
    ("guides", "Guides", "Step by step: from the first project to your own theme."),
]

# Each group's own page, where its name in the menu leads: its path, title, description, main
# title and lead.
GROUP_PAGES = {
    "code": ("code/", "Code editing: languages, completion, refactoring — Lumen",
             "How Lumen helps you write code: PHP, JavaScript, Rust, C++ and seventeen more languages, completion, refactoring, navigation, templates and diffs.",
             "Write, read and change code", "Twenty-one languages, completion that knows your types, changes you see before they're made, and answers to “who uses this?”."),
    "data": ("data-and-web/", "SQL, HTTP, HTML, Markdown and diagrams — Lumen editor",
             "The tools around your code, inside the editor: an SQL client, a query profiler, an HTTP client, HTML and Markdown previews, CSV tables and diagrams.",
             "Databases, requests and pages", "What usually needs four other apps: your database, your API's requests, the page as it renders and the diagram that explains it."),
    "project": ("project/", "Git, AI agents, notes and remote projects — Lumen",
                "Everything around a project in one window: Git, AI agent sessions, notes, local history, files over SFTP or FTP, and a terminal with its own history.",
                "Everything around the project", "Its history, its notes, the agents working on it, the server it lives on and the shell that runs it."),
    "app": ("editor/", "Themes, performance, privacy and accessibility — Lumen",
            "About the editor itself: themes and a studio to make yours, what each part costs, how it stays fast, accessibility, and what it keeps to itself.",
            "The editor itself", "How it looks, what it costs to run, who can use it, and what it never tells anyone."),
    "guides": ("guides/", "Guides: learn Lumen step by step",
               "Step-by-step guides for Lumen: the first project, every shortcut, connecting a database, testing an API, finding a slow query, Claude Code and themes.",
               "Learn it step by step", "Short guides, each for one thing you want done, with the keys to press and the code to copy."),
}

# What a search engine shows of a title and a description before cutting it.
TITLE_MAX = 60
DESCRIPTION = (110, 160)

# The app's modules that need no page, each with why.
NO_PAGE = {}

# Where each "Download" button leads: the release of the version the site shows.
RELEASE = "https://github.com/binary-cube/lumen-ide/releases/tag/v{{version}}"

# The files copied as they are, beside the pages.
COPIED = ["banner.webp", "icon.png", "og.png", "robots.txt", "404.html", "google8cc57e524d48b11a.html", "fonts"]

# A row of text and a picture: the picture's side the wider one, whichever it is.
WIDE_RIGHT = "lg:grid-cols-[1fr_1.5fr]"
WIDE_LEFT = "lg:grid-cols-[1.5fr_1fr]"

# A bullet's mark, as the home's lists have it.
BULLET = '<span class="mt-[11px] h-px w-3 shrink-0 bg-accent"></span>'


def esc(text):
    return html.escape(text, quote=True)


def inline(text):
    """A text with `code` and **bold** made into HTML (the rest escaped)."""
    text = esc(text)
    text = re.sub(r"`([^`]+)`", r'<code class="font-mono text-[13px] text-ink">\1</code>', text)
    text = re.sub(r"\*\*([^*]+)\*\*", r'<b class="font-semibold text-ink">\1</b>', text)
    text = re.sub(
        # Its text may be a code of its own, whose class holds a `]`.
        r"\[((?:<code[^>]*>[^<]*</code>|[^\]])+)\]\(([^)]+)\)",
        r'<a class="text-ink underline decoration-line underline-offset-4 hover:decoration-ink" href="\2">\1</a>',
        text,
    )
    return text


def page_html(layout, page, menus):
    """`page` (its title, description, path, content, structured data) in the layout."""
    root = "../" * page["path"].count("/")
    out = layout
    for key, value in [
        ("{{title}}", esc(page["title"])),
        ("{{description}}", esc(page["description"])),
        ("{{canonical}}", BASE + page["path"]),
        ("{{share}}", BASE + page.get("share", "og.png")),
        ("{{share_width}}", "1200" if "share" in page else "1280"),
        ("{{share_height}}", "630" if "share" in page else "640"),
        ("{{structured}}", page.get("structured", "")),
        ("{{menu}}", menus["bar"]),
        ("{{panels}}", menus["panels"]),
        ("{{footer}}", menus["footer"]),
        ("{{content}}", page["content"]),
    ]:
        out = out.replace(key, value)
    out = re.sub(r"\{\{picture:([a-z0-9-]+)\}\}", lambda m: picture(m[1]), out)
    return out.replace("{{version}}", version()).replace("{{root}}", root)


def version():
    """The version the site shows and downloads: the newest one published (`RELEASED`, asked by
    the workflow that publishes the site), else the workspace's."""
    if released := os.environ.get("RELEASED", "").removeprefix("v"):
        return released
    return re.search(r'(?ms)^\[workspace\.package\].*?^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"))[1]


def json_ld(data):
    return '<script type="application/ld+json">\n' + json.dumps({"@context": "https://schema.org", **data}, indent=2, ensure_ascii=False) + "\n</script>"


def crumbs(*path):
    """The way to a page, for search engines: its (name, path) from the home."""
    return json_ld({"@type": "BreadcrumbList", "itemListElement": [
        {"@type": "ListItem", "position": i, "name": name, "item": BASE + at}
        for i, (name, at) in enumerate([("Lumen", ""), *path], 1)
    ]})


def frame(inner, *, first=False, marks=True):
    """A row of the page: the line across it, the frame's column, its marks."""
    border = "" if first else "border-t border-line"
    m = "marks " if marks and not first else ""
    return f'''  <div class="{border}">
    <div class="{m}mx-auto max-w-frame border-x border-line">
{inner}
    </div>
  </div>
'''


HATCH = '  <div class="hatch h-6 border-t border-line"></div>\n'


def pictures():
    """The pictures by name (`pictures.json`)."""
    return {p["name"]: p for p in json.loads((SITE / "pictures.json").read_text(encoding="utf-8"))}


def picture(name, eager=False):
    """A picture of the app, in the theme the page is read in (the other isn't downloaded); a
    click opens it whole."""
    shot = pictures()[name]
    alt, imgs = esc(shot["alt"]), []
    for theme, shown in [("light", "block dark:hidden"), ("dark", "hidden dark:block")]:
        file = f"{{{{root}}}}screenshots/{name}-{theme}"
        wide = f' srcset="{file}.webp 1600w, {file}@2x.webp 3200w" sizes="(min-width: 1120px) 1070px, 95vw"' if shot.get("large") else ""
        loading = 'fetchpriority="high"' if eager and theme == "dark" else 'loading="lazy"'
        whole = f"{file}@2x.webp" if shot.get("large") else f"{file}.webp"
        imgs.append(f'<a href="{whole}" target="_blank" class="{shown} cursor-zoom-in"><img src="{file}.webp"{wide} width="1600" height="1000" {loading} decoding="async" class="w-full" alt="{alt}"></a>')
    return f'''      <div class="relative overflow-hidden rounded-lg border border-line bg-raised shot">
        {imgs[0]}
        {imgs[1]}
      </div>'''


def feature(data, others):
    """A feature's page from its data (see the module's doc); `others`: every page by slug."""
    parts = []
    hero = f'''      <div class="relative overflow-hidden px-4 pb-12 pt-14 sm:px-10 sm:pt-20">
        <div class="glow pointer-events-none absolute inset-0"></div>
        <div class="relative max-w-3xl">
          <p class="font-mono text-xs uppercase tracking-[0.14em] text-faint"><a class="hover:text-ink" href="{{{{root}}}}">Lumen</a> / <a class="hover:text-ink" href="{{{{root}}}}{GROUP_PAGES[data['group']][0]}">{esc(group_name(data['group']))}</a> / <span class="text-accent">{esc(data["nav"])}</span></p>
          <h1 class="mt-5 font-serif text-4xl font-normal leading-[1.1] tracking-tight sm:text-5xl">{esc(data["heading"])}</h1>
          <p class="mt-6 max-w-2xl text-base leading-7 text-muted sm:text-lg">{inline(data["lead"])}</p>
          <div class="mt-8 flex flex-wrap gap-3 text-[15px]">
            <a target="_blank" rel="noopener" href="{RELEASE}" class="inline-flex items-center gap-3 rounded-md bg-ink px-4 py-2.5 font-medium text-page hover:opacity-90">Download Lumen <span class="key !border-page/30 !text-page/70">D</span></a>
            <a target="_blank" rel="noopener" href="https://github.com/binary-cube/lumen-ide" class="inline-flex items-center gap-3 rounded-md border border-line bg-raised px-4 py-2.5 text-ink hover:border-faint">Source on GitHub <span class="key">G</span></a>
          </div>
        </div>
      </div>'''
    parts.append(frame(hero, first=True))
    if data.get("image"):
        parts.append(frame(f'''      <div class="p-3 sm:p-6">
{picture(data["image"], eager=True)}
      </div>'''))
    parts.append(HATCH)
    rows = []
    for i, section in enumerate(data.get("sections", [])):
        points = "".join(
            f'<li class="flex gap-3">{BULLET}<span>{inline(p)}</span></li>' for p in section.get("points", [])
        )
        if points:
            points = f'<ul class="mt-4 space-y-2 text-[15px] leading-7 text-muted">{points}</ul>'
        said = "".join(f'<p class="mt-4 text-[15px] leading-7 text-muted">{inline(p)}</p>' for p in section.get("text", []))
        example = code(section["code"]) if section.get("code") else ""
        # Beside a picture there's room for a short example only: the rest is said under them.
        beside, under = (said, example) if section.get("image") else (said + example, "")
        text = f'''        <div class="{'min-w-0 ' if not section.get('image') else ''}p-6 sm:p-10 lg:py-14{' lg:order-2' if i % 2 and section.get('image') else ''}">
          <p class="font-mono text-xs text-faint">{i + 1:02d}</p>
          <h2 class="mt-2 font-serif text-2xl tracking-tight">{esc(section["title"])}</h2>
          <p class="mt-3 text-[15px] leading-7 text-ink/90">{inline(section.get("lead", ""))}</p>
          {points}{beside}
        </div>'''
        if section.get("image"):
            side = "lg:border-r" if i % 2 else "lg:border-l"
            pic = f'''        <div class="relative overflow-hidden border-line p-3 max-lg:border-t sm:p-6 {side}">
          <div class="glow pointer-events-none absolute inset-0"></div>
{picture(section["image"])}
        </div>'''
            rows.append(f'''      <div class="grid items-center {'border-t border-line' if i else ''} {WIDE_LEFT if i % 2 else WIDE_RIGHT}">
{text}
{pic}
      </div>''')
            if under:
                rows.append(f'''      <div class="px-6 pb-10 sm:px-10"><div class="max-w-3xl">{under}</div></div>''')
        else:
            rows.append(f'''      <div class="{'border-t border-line' if i else ''}">
      <div class="max-w-3xl">
{text}
      </div></div>''')
    if rows:
        parts.append(frame("\n".join(rows)))
    if data.get("shortcuts"):
        parts.append(frame(shortcuts_table()))
    faq = data.get("faq", [])
    if faq:
        items = "".join(
            f'''        <div class="p-6 sm:p-10"><h3 class="font-serif text-lg">{esc(q["q"])}</h3><p class="mt-3 text-[15px] leading-7 text-muted">{inline(q["a"])}</p></div>
'''
            for q in faq
        )
        parts.append(HATCH)
        parts.append(frame(f'''      <div class="px-4 pb-6 pt-14 sm:px-10">
        <p class="font-mono text-xs uppercase tracking-[0.14em] text-faint">Questions</p>
        <h2 class="mt-3 font-serif text-3xl tracking-tight">What people ask</h2>
      </div>
      <div class="grid border-t border-line sm:grid-cols-2 [&>*]:border-line max-sm:[&>*]:border-b sm:[&>*:nth-child(odd)]:border-r sm:[&>*:nth-child(-n+2)]:border-b">
{items}      </div>'''))
    related = [others[slug] for slug in data.get("related", [])]
    if related:
        parts.append(frame(f'''      <div class="px-4 pb-6 pt-14 sm:px-10">
        <p class="font-mono text-xs uppercase tracking-[0.14em] text-faint">More of Lumen</p>
      </div>
{cards(related)}'''))
    structured = [crumbs((group_name(data["group"]), GROUP_PAGES[data["group"]][0]), (data["nav"], data["slug"] + "/"))]
    if faq:
        structured.append(json_ld({"@type": "FAQPage", "mainEntity": [
            {"@type": "Question", "name": q["q"], "acceptedAnswer": {"@type": "Answer", "text": plain(q["a"])}}
            for q in faq
        ]}))
    return "".join(parts), "\n".join(structured)


def code(example):
    """An example of code, scrolled sideways where it's wider than the page."""
    return (f'<pre class="mt-5 overflow-x-auto rounded-lg border border-line bg-raised p-4 font-mono text-[13px] leading-6 text-ink" '
            f'tabindex="0"><code>{esc(example["text"])}</code></pre>')


# The keys as each system writes them: (as the app's list has them, macOS's, the others').
KEYS = [("CmdOrCtrl", "⌘", "Ctrl"), ("Ctrl", "⌃", "Ctrl"), ("Alt", "⌥", "Alt"), ("Shift", "⇧", "Shift"),
        ("Enter", "↵", "Enter"), ("Backspace", "⌫", "Backspace"), ("Up", "↑", "↑"), ("Down", "↓", "↓"),
        ("Left", "←", "←"), ("Right", "→", "→"), ("Space", "Space", "Space"),
        ("NumpadAdd", "Num +", "Num +"), ("NumpadSubtract", "Num −", "Num −")]


def keys(shortcut, mac):
    """A shortcut (`CmdOrCtrl+Shift+F`) as `mac` or the other systems write it."""
    names = {name: (on_mac if mac else elsewhere) for name, on_mac, elsewhere in KEYS}
    parts = [names.get(k, k) for k in re.sub(r"^(mac|pc):", "", shortcut).split("+") if k] or ["+"]
    return "".join(parts) if mac else "+".join(parts)


def shortcuts():
    """The shortcuts by group: (what it does, its keys). Those of the app's own commands are read
    from the list its tests keep; a module's are written here and looked for in the code."""
    kept = dict(re.findall(r"(?m)^default (\S+) = (.*)$", KEYMAP.read_text(encoding="utf-8")))
    groups = json.loads(SHORTCUTS.read_text(encoding="utf-8"))
    return [(g["name"], [(row["does"], kept[row["command"]].split(" | ") if "command" in row else row["keys"])
                         for row in g["rows"]]) for g in groups]


def shortcuts_table():
    """Every shortcut, a table for each group: on macOS, on Windows and Linux."""
    def cell(all_keys, mac):
        system = "mac" if mac else "pc"
        mine = [k for k in all_keys if ":" not in k or k.startswith(system)]
        return " ".join(f'<span class="key">{esc(keys(k, mac))}</span>' for k in mine)

    tables = "".join(
        f'''        <div class="p-6 sm:p-10"><h2 class="font-serif text-2xl tracking-tight">{esc(name)}</h2>
        <div class="mt-5 overflow-x-auto"><table class="w-full text-left text-[15px]"><thead><tr class="border-b border-line font-mono text-xs uppercase tracking-[0.14em] text-faint"><th class="py-2 pr-4 font-normal">What it does</th><th class="py-2 pr-4 font-normal">macOS</th><th class="py-2 font-normal">Windows, Linux</th></tr></thead><tbody>{"".join(f'<tr class="border-b border-line text-muted"><td class="py-2.5 pr-4 text-ink/90">{esc(does)}</td><td class="whitespace-nowrap py-2.5 pr-4">{cell(k, True)}</td><td class="whitespace-nowrap py-2.5">{cell(k, False)}</td></tr>' for does, k in rows)}</tbody></table></div></div>
''' for name, rows in shortcuts())
    return f'      <div class="[&>*+*]:border-t [&>*]:border-line">\n{tables}      </div>'


def plain(text):
    """A text without its marks (`code`, **bold**, links)."""
    return re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", re.sub(r"[`*]", "", text))


def cards(pages):
    """Pages as cards, three on a row: a name, a line about each."""
    items = "".join(
        f'''        <a href="{{{{root}}}}{esc(p["slug"])}/" class="block border-b border-line p-6 hover:bg-raised sm:border-r sm:p-8"><h3 class="font-serif text-xl">{esc(p["nav"])} <span class="text-accent">→</span></h3><p class="mt-3 text-[15px] leading-7 text-muted">{inline(p["card"])}</p></a>
'''
        for p in pages
    )
    return f'''      <div class="-mb-px grid border-t border-line sm:-mr-px sm:grid-cols-2 lg:grid-cols-3">
{items}      </div>'''


def group_name(id):
    return next(name for i, name, _ in GROUPS if i == id)


def rows(pages):
    """Pages as rows of the home: what each is about on a side, its picture on the other."""
    out = []
    for i, p in enumerate(pages):
        points = "".join(f'<li class="flex gap-3">{BULLET}<span>{inline(s["title"])}</span></li>' for s in p["sections"][:4])
        side = "lg:border-r" if i % 2 else "lg:border-l"
        out.append(f'''      <div class="grid items-center border-t border-line {WIDE_LEFT if i % 2 else WIDE_RIGHT}">
        <div class="p-6 sm:p-10 lg:py-14{' lg:order-2' if i % 2 else ''}">
          <p class="font-mono text-xs text-faint">{i + 1:02d}</p>
          <h3 class="mt-2 font-serif text-2xl tracking-tight"><a class="hover:text-accent" href="{{{{root}}}}{esc(p["slug"])}/">{esc(p["nav"])}</a></h3>
          <p class="mt-3 text-[15px] leading-7 text-ink/90">{inline(p["card"])}</p>
          <ul class="mt-4 space-y-2 text-[15px] leading-7 text-muted">{points}</ul>
          <p class="mt-5 text-[15px]"><a class="text-ink underline decoration-line underline-offset-4 hover:decoration-ink" href="{{{{root}}}}{esc(p["slug"])}/">More about {esc(p["nav"])} <span class="text-accent">→</span></a></p>
        </div>
        <div class="relative overflow-hidden border-line p-3 max-lg:border-t sm:p-6 {side}">
          <div class="glow pointer-events-none absolute inset-0"></div>
{picture(p["image"])}
        </div>
      </div>''')
    return "\n".join(out)


def all_features(features):
    """The page listing every feature's, by group."""
    count = sum(p["group"] != "guides" for p in features)
    parts = [frame(f'''      <div class="relative overflow-hidden px-4 pb-12 pt-14 sm:px-10 sm:pt-20">
        <div class="glow pointer-events-none absolute inset-0"></div>
        <div class="relative max-w-3xl">
          <p class="font-mono text-xs uppercase tracking-[0.14em] text-faint"><a class="hover:text-ink" href="{{{{root}}}}">Lumen</a> / <span class="text-accent">Features</span></p>
          <h1 class="mt-5 font-serif text-4xl font-normal leading-[1.1] tracking-tight sm:text-5xl">Everything Lumen does</h1>
          <p class="mt-6 max-w-2xl text-base leading-7 text-muted sm:text-lg">Every feature is a module: there when you need it, gone when you don't. {count} pages, each with what it does and how it looks, and guides to start with.</p>
        </div>
      </div>''', first=True)]
    for id, name, about in GROUPS:
        parts.append(frame(f'''      <div id="{id}" class="px-4 pb-8 pt-14 sm:px-10">
        <h2 class="font-serif text-3xl tracking-tight"><a class="hover:text-accent" href="{{{{root}}}}{GROUP_PAGES[id][0]}">{esc(name)}</a></h2>
        <p class="mt-3 text-[15px] leading-7 text-muted">{esc(about)}</p>
      </div>
{cards([p for p in features if p["group"] == id])}'''))
    return "".join(parts)


def icon(name, look):
    """One of the app's own icons, drawn in the text's color."""
    drawn = (ICONS / f"{name}.svg").read_text(encoding="utf-8")
    inner = re.search(r"<svg[^>]*>(.*)</svg>", drawn, re.S)[1]
    return (f'<svg class="{look}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" '
            f'stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{inner.strip()}</svg>')


def group_page(id, pages):
    """A group's page: each of its pages with its icon, what it's about and what it holds."""
    _, _, _, heading, lead = GROUP_PAGES[id]
    name = group_name(id)
    hero = f'''      <div class="relative overflow-hidden px-4 pb-12 pt-14 sm:px-10 sm:pt-20">
        <div class="glow pointer-events-none absolute inset-0"></div>
        <div class="relative max-w-3xl">
          <p class="font-mono text-xs uppercase tracking-[0.14em] text-faint"><a class="hover:text-ink" href="{{{{root}}}}">Lumen</a> / <span class="text-accent">{esc(name)}</span></p>
          <h1 class="mt-5 font-serif text-4xl font-normal leading-[1.1] tracking-tight sm:text-5xl">{esc(heading)}</h1>
          <p class="mt-6 max-w-2xl text-base leading-7 text-muted sm:text-lg">{inline(lead)}</p>
        </div>
      </div>'''
    cells = ""
    for p in pages:
        holds = "".join(f'<li class="flex gap-3">{BULLET}<span>{inline(s["title"])}</span></li>' for s in p["sections"][:4])
        cells += f'''        <a href="{{{{root}}}}{esc(p["slug"])}/" class="group block border-b border-line p-6 hover:bg-raised sm:border-r sm:p-8">
          <span class="grid h-10 w-10 place-items-center rounded-md border border-line bg-page text-muted group-hover:text-accent">{icon(p["icon"], "h-5 w-5")}</span>
          <h2 class="mt-4 font-serif text-xl">{esc(p["nav"])} <span class="text-accent">→</span></h2>
          <p class="mt-2 text-[15px] leading-7 text-ink/90">{inline(p["card"])}</p>
          <ul class="mt-3 space-y-1 text-[14px] leading-6 text-muted">{holds}</ul>
        </a>
'''
    others = "".join(f'<a href="{{{{root}}}}{GROUP_PAGES[i][0]}" class="text-ink underline decoration-line underline-offset-4 hover:decoration-ink">{esc(n)}</a>'
                     for i, n, _ in GROUPS if i != id)
    return (frame(hero, first=True)
            + frame(f'''      <div class="-mb-px grid sm:-mr-px sm:grid-cols-2 lg:grid-cols-3">
{cells}      </div>''')
            + frame(f'''      <div class="flex flex-wrap items-center gap-x-6 gap-y-3 px-4 py-10 text-[15px] text-muted sm:px-10"><span>See also</span>{others}<a href="{{{{root}}}}features/" class="text-ink underline decoration-line underline-offset-4 hover:decoration-ink">All features</a></div>'''))


def panel(id, name, about, pages):
    """A group's panel under the header: its pages on the left; on the right, the one pointed at
    (`menu.json`, read when the first panel opens: the layout's script)."""
    rows = "".join(
        f'''<a href="{{{{root}}}}{esc(p["slug"])}/" data-page="{esc(p["slug"])}" class="mega-row group flex items-center gap-3 border-l-2 border-transparent px-5 py-2 text-[15px] text-muted"><span class="mega-icon grid h-8 w-8 shrink-0 place-items-center rounded-md border border-line bg-page">{icon(p["icon"], "h-4 w-4")}</span><span class="flex-1 truncate">{esc(p["nav"])}</span>{icon("chevron-right", "h-3.5 w-3.5 text-faint")}</a>'''
        for p in pages)
    return f'''<div id="menu-{id}" class="mega-panel absolute inset-x-0 top-full hidden" role="region" aria-label="{esc(name)}">
    <div class="mx-auto grid max-w-frame grid-cols-[18rem_1fr] overflow-hidden rounded-b-xl border border-t-0 border-line bg-raised shadow-2xl shadow-black/40">
      <div class="flex flex-col border-r border-line bg-page/60">
        <div class="flex-1 py-3">{rows}</div>
        <a href="{{{{root}}}}{GROUP_PAGES[id][0]}" class="flex items-center justify-between border-t border-line px-5 py-3.5 text-[15px] text-ink hover:text-accent">{"All guides" if id == "guides" else f"All of “{esc(name)}”"} <span class="text-accent">→</span></a>
      </div>
      <div class="flex min-h-[30rem] flex-col p-8">
        <div class="mega-shown flex-1" aria-live="off"><h2 class="font-serif text-2xl tracking-tight text-ink">{esc(name)}</h2><p class="mt-3 text-[15px] leading-7 text-muted">{esc(about)}</p></div>
        <div class="mt-6 flex items-center gap-4 rounded-lg border border-line bg-page px-5 py-4">
          <img src="{{{{root}}}}icon.png" alt="" width="36" height="36" class="h-9 w-9 rounded-md">
          <div class="flex-1"><p class="text-[15px] font-medium text-ink">Free and open source</p><p class="text-[13px] text-faint">For macOS, Windows and Linux. No account, no telemetry.</p></div>
          <a target="_blank" rel="noopener" href="{RELEASE}" class="rounded-md bg-ink px-4 py-2 text-sm font-medium text-page hover:opacity-90">Download Lumen</a>
        </div>
      </div>
    </div>
  </div>
  '''


def pointed_at(features):
    """What a menu's panel shows of each page, by slug: read once, when a panel first opens."""
    return {p["slug"]: {"name": p["nav"], "about": p["card"], "points": [plain(s["title"]) for s in p["sections"][:5]],
                        "image": p.get("image")} for p in features}


def searched(features):
    """What the drawer's search reads of each page: its name, then its lines, the line it's
    presented with first, its sections' titles after it (`titles` of them), then all it says."""
    def lines(p):
        said = [p["lead"]]
        for s in p["sections"]:
            said += [s["lead"], *s["points"], *s.get("text", [])]
        for asked in p["faq"]:
            said += [asked["q"], asked["a"]]
        return [p["card"], *[s["title"] for s in p["sections"]], *said]
    return [{"slug": p["slug"], "name": p["nav"], "titles": len(p["sections"]),
             "lines": [plain(line).replace("{{version}}", version()) for line in lines(p) if line]} for p in features]


def menus(features):
    """The header's menus (a group each; a small screen's drawer is made from their panels, by
    the layout's script) and the footer's lists."""
    link = '<a href="{{{{root}}}}{slug}/" class="{look}">{nav}</a>'

    def links(id, look):
        return "".join(link.format(slug=esc(p["slug"]), nav=esc(p["nav"]), look=look) for p in features if p["group"] == id)

    bar = "".join(f'''<a href="{{{{root}}}}{GROUP_PAGES[id][0]}" class="mega hidden items-center gap-1.5 rounded px-3 py-1.5 hover:text-ink lg:flex" data-panel="menu-{id}" aria-expanded="false" aria-controls="menu-{id}">{esc(name)}<svg class="chevron h-3 w-3" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg></a>
      ''' for id, name, _ in GROUPS)
    panels = "".join(panel(id, name, about, [p for p in features if p["group"] == id]) for id, name, about in GROUPS)
    footer = "".join(f'<div><a href="{{{{root}}}}{GROUP_PAGES[id][0]}" class="font-mono text-xs uppercase tracking-[0.14em] hover:text-ink">{esc(name)}</a><div class="mt-3 space-y-2">{links(id, "block hover:text-ink")}</div></div>' for id, name, _ in GROUPS)
    return {"bar": bar, "panels": panels, "footer": footer}


def changed(*files):
    """The day the files last changed, as Git knows it (today: not committed yet)."""
    asked = subprocess.run(["git", "log", "-1", "--format=%cs", "--", *map(str, files)],
                           cwd=ROOT, capture_output=True, text=True)
    return asked.stdout.strip()


def changelog():
    """CHANGELOG.md as the changelog page's content: its releases, their parts, their points."""
    lines = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8").splitlines()
    blocks, items, para = [], [], []

    def flush_list():
        if items:
            lis = "".join(f'<li class="flex gap-3">{BULLET}<span>{inline(i)}</span></li>' for i in items)
            blocks.append(f'<ul class="mt-4 space-y-2 text-[15px] leading-7 text-muted">{lis}</ul>')
            items.clear()

    def flush_para():
        if para:
            blocks.append(f'<p class="mt-4 text-[15px] leading-7 text-muted">{inline(" ".join(para))}</p>')
            para.clear()

    for line in lines:
        if line.startswith("# "):
            continue
        if line.startswith("## "):
            flush_list(); flush_para()
            blocks.append(f'<h2 class="mt-12 border-t border-line pt-10 font-serif text-3xl tracking-tight first:mt-0 first:border-0 first:pt-0">{esc(line[3:])}</h2>')
        elif line.startswith("### "):
            flush_list(); flush_para()
            blocks.append(f'<h3 class="mt-8 font-mono text-xs uppercase tracking-[0.14em] text-accent">{esc(line[4:])}</h3>')
        elif line.startswith("- "):
            flush_para()
            items.append(line[2:])
        elif line.startswith("  ") and items:
            items[-1] += " " + line.strip()
        elif not line.strip():
            flush_list(); flush_para()
        else:
            para.append(line.strip())
    flush_list(); flush_para()
    body = "\n".join(blocks)
    hero = '''      <div class="px-4 pb-10 pt-14 sm:px-10 sm:pt-20">
        <p class="font-mono text-xs uppercase tracking-[0.14em] text-faint"><a class="hover:text-ink" href="{{root}}">Lumen</a> / <span class="text-accent">Changelog</span></p>
        <h1 class="mt-5 font-serif text-4xl font-normal leading-[1.1] tracking-tight sm:text-5xl">What changed in Lumen</h1>
        <p class="mt-6 max-w-2xl text-base leading-7 text-muted sm:text-lg">Every release, what it brings. Each one's downloads are on the <a target="_blank" rel="noopener" class="text-ink underline decoration-line underline-offset-4 hover:decoration-ink" href="https://github.com/binary-cube/lumen-ide/releases">releases page</a>.</p>
      </div>'''
    return frame(hero, first=True) + frame(f'''      <div class="max-w-3xl px-4 py-12 sm:px-10">
{body}
      </div>''')


def read_features():
    """The features' pages, in their groups' order, then as their `order` says."""
    places = [id for id, _, _ in GROUPS]
    pages = [{**json.loads(f.read_text(encoding="utf-8")), "file": f} for f in PAGES.glob("*.json")]
    return sorted(pages, key=lambda p: (places.index(p["group"]), p.get("order", 100), p["nav"]))


def shown(data):
    """The pictures a page shows, its own first."""
    return [s["image"] for s in [data, *data.get("sections", [])] if s.get("image")]


def build(out):
    """The site in `out`; its pages."""
    features = read_features()
    by_slug = {p["slug"]: p for p in features}
    home = (PAGES / "index.html").read_text(encoding="utf-8")
    # The features it presents, from their own pages: `{{rows:…}}`, `{{cards:…}}`.
    named = [by_slug[slug] for slug in re.search(r"\{\{rows:([^}]*)\}\}", home)[1].split()]
    on_home = re.findall(r"\{\{picture:([a-z0-9-]+)\}\}", home) + [p["image"] for p in named]
    for kind, made in [("rows", rows), ("cards", cards)]:
        home = re.sub(r"\{\{" + kind + r":([^}]*)\}\}", lambda m: made([by_slug[slug] for slug in m[1].split()]), home)
    pages = [{
        "path": "",
        "title": "Lumen IDE — a fast, native code editor in Rust",
        "description": "A free, open source code editor and IDE written in Rust: PHP, JavaScript, Rust and more, with Git, SQL, HTTP and AI agents. For macOS, Windows, Linux.",
        "content": home,
        "structured": (PAGES / "index.jsonld").read_text(encoding="utf-8").strip(),
        "shown": on_home,
        "from": [PAGES / "index.html"],
    }, {
        "path": "features/",
        "title": "Features — Lumen IDE, a native code editor",
        "description": "Everything Lumen does, by page: languages, refactoring, databases, HTTP requests, Git, AI agents, notes, diagrams, remote projects, themes and more.",
        "content": all_features(features),
        "structured": crumbs(("Features", "features/")),
        "from": [PAGES],
    }]
    for id, name, _ in GROUPS:
        path, title, description, _, _ = GROUP_PAGES[id]
        mine = [p for p in features if p["group"] == id]
        pages.append({
            "path": path, "title": title, "description": description,
            "content": group_page(id, mine),
            "structured": crumbs((name, path)),
            "from": [p["file"] for p in mine],
        })
    for data in features:
        content, structured = feature(data, by_slug)
        pages.append({
            "path": data["slug"] + "/",
            "title": data["title"],
            "description": data["description"],
            "content": content,
            "structured": structured,
            "shown": shown(data),
            "from": [data["file"]],
        })
        if data.get("image"):
            pages[-1]["share"] = f"screenshots/{data['image']}-share.jpg"
    pages.append({
        "path": "changelog/",
        "title": "Changelog — Lumen IDE",
        "description": "What changed in each release of Lumen, the fast native code editor: new features, what got faster, what was fixed, from the first beta to today.",
        "content": changelog(),
        "structured": crumbs(("Changelog", "changelog/")),
        "from": [ROOT / "CHANGELOG.md"],
    })
    layout = (SITE / "layout.html").read_text(encoding="utf-8")
    around = menus(features)
    out.mkdir(parents=True, exist_ok=True)
    for page in pages:
        target = out / page["path"] / "index.html"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(page_html(layout, page, around), encoding="utf-8")
    for name in COPIED:
        if (SITE / name).is_dir():
            shutil.copytree(SITE / name, out / name, dirs_exist_ok=True)
        else:
            shutil.copy2(SITE / name, out / name)
    shots = out / "screenshots"
    shots.mkdir(exist_ok=True)
    for shot in [*SHOTS.glob("*.webp"), *SHOTS.glob("*.jpg")]:
        shutil.copy2(shot, shots / shot.name)
    shutil.copy2(ROOT / "assets" / "app-icon-256.png", out / "app-icon-256.png")
    (out / "menu.json").write_text(json.dumps(pointed_at(features), ensure_ascii=False), encoding="utf-8")
    (out / "search.json").write_text(json.dumps(searched(features), ensure_ascii=False), encoding="utf-8")
    (out / "sitemap.xml").write_text(sitemap(pages), encoding="utf-8")
    return pages


def sitemap(pages):
    """Every page, the day it changed, the pictures it shows."""
    urls = []
    for page in pages:
        day = changed(*page["from"])
        images = "".join(f"<image:image><image:loc>{BASE}screenshots/{name}-dark.webp</image:loc></image:image>"
                         for name in page.get("shown", []))
        urls.append(f"  <url><loc>{BASE}{page['path']}</loc>{f'<lastmod>{day}</lastmod>' if day else ''}{images}</url>\n")
    return ('<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" '
            f'xmlns:image="http://www.google.com/schemas/sitemap-image/1.1">\n{"".join(urls)}</urlset>\n')


def problems(out, pages):
    """What's wrong with the site built in `out`: each in a line."""
    found, features = [], read_features()
    for page in pages:
        where = page["path"] or "the home"
        if len(page["title"]) > TITLE_MAX:
            found.append(f"{where}: the title has {len(page['title'])} characters, at most {TITLE_MAX}")
        low, high = DESCRIPTION
        if not low <= len(page["description"]) <= high:
            found.append(f"{where}: the description has {len(page['description'])} characters, {low} to {high} wanted")
        text = (out / page["path"] / "index.html").read_text(encoding="utf-8")
        if text.count("<h1") != 1:
            found.append(f"{where}: {text.count('<h1')} main titles, one wanted")
        for left in set(re.findall(r"\{\{[^}]*\}\}", re.sub(r"<code.*?</code>", "", text, flags=re.S))):
            found.append(f"{where}: {left} is left as written")
        if "](http" in re.sub(r"<(code|pre).*?</\1>", "", text, flags=re.S):
            found.append(f"{where}: a link is left as written")
        # The newest release that isn't a beta may be the web engine's, never the app's.
        if "/releases/latest" in text:
            found.append(f"{where}: a download from /releases/latest: name the version ({{{{version}}}})")
        for link in set(re.findall(r'(?:href|src)="([^"#:]+)"', text)):
            to = (out / page["path"] / link).resolve()
            if not (to / "index.html" if link.endswith("/") or to.is_dir() else to).exists() and not link.endswith("site.css"):
                found.append(f"{where}: {link} leads nowhere")
    for key in ("title", "description"):
        values = [p[key] for p in pages]
        found += [f"the same {key} on several pages: {v}" for v in sorted({v for v in values if values.count(v) > 1})]
    modules = re.findall(r'^package = "([^"]+)"', (ROOT / "modules.toml").read_text(encoding="utf-8"), re.M)
    told = {m for p in features for m in p.get("modules", [])}
    for module in modules:
        if module not in told and module not in NO_PAGE:
            found.append(f"the module {module} is on no page: name it in a page's `modules` (site/pages), with what it does")
    for module in sorted((told | set(NO_PAGE)) - set(modules)):
        found.append(f"{module} isn't a module of modules.toml")
    # A module's shortcut: its command's name in the code, its keys right after it.
    code_text = "\n".join(f.read_text(encoding="utf-8") for f in (ROOT / "crates").rglob("src/**/*.rs"))
    for group in json.loads(SHORTCUTS.read_text(encoding="utf-8")):
        for row in group["rows"]:
            for key in row.get("keys", []):
                if not any(f'"{key}"' in code_text[m.end():m.end() + 260] for m in re.finditer(re.escape(f'"{row["named"]}"'), code_text)):
                    found.append(f"the shortcut {key} isn't {row['named']}'s any more (site/shortcuts.json)")
    used = {name for p in pages for name in p.get("shown", [])}
    for name in sorted(set(pictures()) - used):
        found.append(f"the picture {name} is on no page")
    return found


def main():
    if "--check" in sys.argv:
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            wrong = problems(out, build(out))
        print("\n".join(wrong) or "the site's pages: ok")
        sys.exit(1 if wrong else 0)
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "_site").resolve()
    print(f"{len(build(out))} pages in {out}")


if __name__ == "__main__":
    main()
