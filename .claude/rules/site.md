# The site and the documentation

Part of the project's rules: [index](project-conventions.md). Related: [working on a step](workflow.md), [privacy](privacy.md).

The site (`site/`, published at https://binary-cube.github.io/lumen-ide/) presents the whole
app to the public and to search engines. Its plan, with what's done and what isn't:
[plan 122](../../docs/plan/122-site-si-documentatie.md).

- **A new feature is documented with it** (asked 2026-12-14): the step that brings something
  the user can see isn't done until the site says it, in the same commit or the next one:
  - its page in `site/pages/<slug>.json` (a section of an existing page for a small one, a page
    of its own for what someone would search for), naming the modules it presents: the gate's
    `site` job (`python3 site/build.py --check`) fails on a module that no page presents;
  - its picture, from a scene named in `site/pictures.json` (`python3 site/pictures.py <name>`:
    both themes, on the demo project of `site/demos/`), never cut by hand;
  - its line in `CHANGELOG.md`, and in the README when it's a headline feature;
  - its box in plan 122 (a page that isn't there yet is added to it, unticked).

  A feature changed or taken out has its page changed with it.
- **Only what's true**: each statement checked in the code or in the app; a limit (one system
  only, partly done) is said. No figure that wasn't measured, no invented reviews or users.
- **Written for who searches**: a title (up to 60 characters) and a description (120–160) of
  the page's own, in the words people use ("SQL client"); one `h1`; pictures with a text that
  describes them; links to the related pages. Plain English, no other products' names.
- **Pictures hold nothing of the user's**: the demo project and an isolated `HOME`, made-up
  names and `example.com` addresses, no temporary path. `pictures.py` refuses one that shows the
  user's or the machine's name; a scene asks only servers started for it, on a free port, never
  a fixed one (a program of the user's may answer there).
- **Nothing asked of another site** by a page: the fonts and the pictures are served with it.
- **The version shown and downloaded** is the newest one published on GitHub (asked by
  `pages.yml`; `Cargo.toml`'s in a local build): a release changes nothing in `site/`, and
  publishing it rebuilds the site. A download names its version (`{{version}}`), never
  `/releases/latest`: the betas aren't counted there, so it may lead to the web engine.
- The site goes live at a push on `main`: pushed only when the user says so.
