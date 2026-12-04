#!/usr/bin/env python3
"""The project's site, built (Python's standard library only).

Every page is the layout (`layout.html`: the head, the header, the footer) around its content:
the home's (`pages/index.html`), each feature's (`pages/<slug>.json`: a hero, sections, a few
questions, related pages, laid out alike here) and the changelog's (`CHANGELOG.md`, made into
HTML). The pictures, the icon, `robots.txt`, the 404 page and the verification file are copied
beside them, and `sitemap.xml` is written with every page. Run by the Pages workflow and for a
preview: `python3 site/build.py <out>` (its styles then compiled by Tailwind into
`<out>/site.css`).
"""

import html
import json
import re
import shutil
import sys
from pathlib import Path

SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
BASE = "https://binary-cube.github.io/lumen-ide/"
PAGES = SITE / "pages"

# The files copied as they are, beside the pages.
COPIED = ["banner.webp", "og.png", "robots.txt", "404.html", "google8cc57e524d48b11a.html"]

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
        r"\[([^\]]+)\]\(([^)]+)\)",
        r'<a class="text-ink underline decoration-line underline-offset-4 hover:decoration-ink" href="\2">\1</a>',
        text,
    )
    return text


def page_html(layout, page):
    """`page` (its title, description, path, content, structured data) in the layout."""
    depth = page["path"].count("/")
    root = "../" * depth
    out = layout
    for key, value in [
        ("{{title}}", esc(page["title"])),
        ("{{description}}", esc(page["description"])),
        ("{{canonical}}", BASE + page["path"]),
        ("{{structured}}", page.get("structured", "")),
        ("{{content}}", page["content"]),
    ]:
        out = out.replace(key, value)
    return out.replace("{{root}}", root)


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


def picture(shot, alt):
    return f'''      <div class="relative overflow-hidden rounded-lg border border-line bg-raised shadow-2xl shadow-black/20">
        <img src="{{{{root}}}}screenshots/{esc(shot)}.png" width="3200" height="2000" loading="lazy" class="w-full" alt="{esc(alt)}">
      </div>'''


def feature(data):
    """A feature's page from its data (see the module's doc)."""
    parts = []
    hero = f'''      <div class="relative overflow-hidden px-4 pb-12 pt-14 sm:px-10 sm:pt-20">
        <div class="glow pointer-events-none absolute inset-0"></div>
        <div class="relative max-w-3xl">
          <p class="font-mono text-xs uppercase tracking-[0.14em] text-faint"><a class="hover:text-ink" href="{{{{root}}}}">Lumen</a> / <span class="text-accent">{esc(data["eyebrow"])}</span></p>
          <h1 class="mt-5 font-serif text-4xl font-normal leading-[1.1] tracking-tight sm:text-5xl">{esc(data["heading"])}</h1>
          <p class="mt-6 max-w-2xl text-base leading-7 text-muted sm:text-lg">{inline(data["lead"])}</p>
          <div class="mt-8 flex flex-wrap gap-3 text-[15px]">
            <a href="{{{{root}}}}download/" class="inline-flex items-center gap-3 rounded-md bg-ink px-4 py-2.5 font-medium text-page hover:opacity-90">Download Lumen <span class="key !border-page/30 !text-page/70">D</span></a>
            <a target="_blank" rel="noopener" href="https://github.com/binary-cube/lumen-ide" class="inline-flex items-center gap-3 rounded-md border border-line bg-raised px-4 py-2.5 text-ink hover:border-faint">Source on GitHub <span class="key">G</span></a>
          </div>
        </div>
      </div>'''
    parts.append(frame(hero, first=True))
    if data.get("image"):
        parts.append(frame(f'''      <div class="p-3 sm:p-6">
{picture(data["image"], data.get("image_alt", data["heading"]))}
      </div>'''))
    parts.append(HATCH)
    rows = []
    for i, section in enumerate(data.get("sections", [])):
        points = "".join(
            f'<li class="flex gap-3">{BULLET}<span>{inline(p)}</span></li>' for p in section.get("points", [])
        )
        text = f'''        <div class="p-6 sm:p-10 lg:py-14{' lg:order-2' if i % 2 else ''}">
          <p class="font-mono text-xs text-faint">{i + 1:02d}</p>
          <h2 class="mt-2 font-serif text-2xl tracking-tight">{esc(section["title"])}</h2>
          <p class="mt-3 text-[15px] leading-7 text-ink/90">{inline(section.get("lead", ""))}</p>
          <ul class="mt-4 space-y-2 text-[15px] leading-7 text-muted">{points}</ul>
        </div>'''
        if section.get("image"):
            side = "lg:border-r" if i % 2 else "lg:border-l"
            pic = f'''        <div class="relative overflow-hidden border-line p-3 max-lg:border-t sm:p-6 {side}">
          <div class="glow pointer-events-none absolute inset-0"></div>
{picture(section["image"], section.get("image_alt", section["title"]))}
        </div>'''
            rows.append(f'''      <div class="grid items-center {'border-t border-line' if i else ''} lg:grid-cols-[1fr_1.5fr]">
{text}
{pic}
      </div>''')
        else:
            rows.append(f'''      <div class="{'border-t border-line' if i else ''}">
{text}
      </div>''')
    if rows:
        parts.append(frame("\n".join(rows)))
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
    related = data.get("related", [])
    if related:
        links = "".join(
            f'''        <a href="{{{{root}}}}{esc(r["slug"])}/" class="block p-6 hover:bg-raised sm:p-10"><h3 class="font-serif text-xl">{esc(r["title"])} <span class="text-accent">→</span></h3><p class="mt-3 text-[15px] leading-7 text-muted">{inline(r["text"])}</p></a>
'''
            for r in related
        )
        parts.append(frame(f'''      <div class="px-4 pb-6 pt-14 sm:px-10">
        <p class="font-mono text-xs uppercase tracking-[0.14em] text-faint">More of Lumen</p>
      </div>
      <div class="grid border-t border-line sm:grid-cols-3 [&>*]:border-line max-sm:[&>*]:border-b sm:[&>*:not(:last-child)]:border-r">
{links}      </div>'''))
    structured = ""
    if faq:
        entities = [
            {"@type": "Question", "name": q["q"], "acceptedAnswer": {"@type": "Answer", "text": re.sub(r"[`*]", "", q["a"])}}
            for q in faq
        ]
        structured = (
            '<script type="application/ld+json">\n'
            + json.dumps({"@context": "https://schema.org", "@type": "FAQPage", "mainEntity": entities}, indent=2)
            + "\n</script>"
        )
    return "".join(parts), structured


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


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "_site").resolve()
    out.mkdir(parents=True, exist_ok=True)
    layout = (SITE / "layout.html").read_text(encoding="utf-8")
    pages = [{
        "path": "",
        "title": "Lumen IDE — a fast, native code editor in Rust",
        "description": "Lumen is a fast, native, GPU-rendered code editor and IDE written in Rust. PHP, JavaScript, TypeScript, HTML, CSS, SCSS, SQL, C/C++, Zig, Lua, Bash, YAML, Markdown; Laravel, Symfony, Yii, Vue, React, htmx; Git, SQL consoles, an HTTP client, a terminal and AI agents built in. Free and open source for macOS, Windows and Linux.",
        "content": (PAGES / "index.html").read_text(encoding="utf-8"),
        "structured": (PAGES / "index.jsonld").read_text(encoding="utf-8").strip(),
    }]
    for source in sorted(PAGES.glob("*.json")):
        data = json.loads(source.read_text(encoding="utf-8"))
        content, structured = feature(data)
        pages.append({
            "path": data["slug"] + "/",
            "title": data["title"],
            "description": data["description"],
            "content": content,
            "structured": structured,
        })
    pages.append({
        "path": "changelog/",
        "title": "Changelog — Lumen IDE",
        "description": "What changed in each release of Lumen, the fast native code editor: new features, what got faster, what was fixed.",
        "content": changelog(),
    })
    for page in pages:
        target = out / page["path"] / "index.html"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(page_html(layout, page), encoding="utf-8")
    for name in COPIED:
        shutil.copy2(SITE / name, out / name)
    shots = out / "screenshots"
    shots.mkdir(exist_ok=True)
    for shot in (ROOT / "docs" / "screenshots").glob("*.png"):
        shutil.copy2(shot, shots / shot.name)
    shutil.copy2(ROOT / "assets" / "app-icon-256.png", out / "app-icon-256.png")
    urls = "".join(
        f"  <url><loc>{BASE}{p['path']}</loc><changefreq>weekly</changefreq><priority>{'1.0' if not p['path'] else '0.8'}</priority></url>\n"
        for p in pages
    )
    (out / "sitemap.xml").write_text(
        f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{urls}</urlset>\n',
        encoding="utf-8",
    )
    print(f"{len(pages)} pages in {out}")


if __name__ == "__main__":
    main()
