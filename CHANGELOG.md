# Changelog

What changed in each release of Lumen. The full notes of every release, with its downloads,
are on the [releases page](https://github.com/binary-cube/lumen-ide/releases).

## 1.0.0-beta.41 — 2026-12-05

### Fixed

- **macOS: the window's buttons stay in place.** After a hover, a change of focus or a window
  floating by, the close, minimize and zoom buttons could sit a few pixels off until the next
  resize; they're put back now.
- **Settings: the list on the left follows the page chosen with ↑ ↓**, down and back up, its
  group's title with it.
- **The area with the keyboard is outlined everywhere**, the editor included (its find bar
  too), and the outline follows a panel as it slides open.

## 1.0.0-beta.40 — 2026-12-05

### New

- **Files of hundreds of megabytes open, and are edited and saved.** A file past 64 MB (up to
  4 GB: a log, a dump, an export) opens in a fraction of a second without being loaded into
  memory, in any encoding (UTF-8, with or without its mark, UTF-16, Latin-1) and with any line
  ending. Its first lines show at once while the rest is counted. You can edit it and save it
  (Save As too); while it's written, its tab is locked, a note over it says so, and the file
  can't be deleted or moved.
- **A log that grows is followed**: its new lines show as they're written, the cursor at its
  end following them.
- **A line of hundreds of megabytes** (a minified JSON) no longer slows the editor: it shows
  its first 256 KB with `…` after them, and the rest stays in the file (found, selected,
  copied, saved).
- **Every file opens without the window waiting**, also when you jump straight to a place in
  it (a definition, a search result, a `file:line:column` link): it's read in the background
  and the cursor goes there when it's ready.
- **Git › Show History on a folder or several entries**: the Git log opens filtered on what you
  chose in the project tree; every Git file command acts on what you right-clicked.

## 1.0.0-beta.39 — 2026-12-05

### New

- **Keyboard navigation in every list and tree.** Click a row and the keys take over: ↑ ↓,
  Home / End and Page Up / Down move; → opens a folder (or goes into it), ← closes it (or goes
  up to its parent); ↵ opens the row (a folder opens or closes); letters search, or jump to a
  name. In the project tree, the agents' sessions, Structure, the diagrams, the database
  tree, Services, the Git log, the local history, the HTTP requests and the Task Manager.
  While you type a new file's name or a rename, the keys stay in the field.
- **You can see where the keys go.** The panel that has the keyboard is outlined finely in
  your theme's accent.
- **Tab** moves between a panel's search and its rows.
- **PHP 8.6** in the PHP data; the web data (CSS, HTML, JavaScript) and SQLite's functions
  brought up to date.

### Fixed

- In HTML, `script` + Tab now expands to `<script></script>`, like `style`; the other
  standard elements that were missing expand too.
- The web engine's "up to date" no longer says "the newest there is" to an older app when a
  newer engine needs the app updated first.

## 1.0.0-beta.38 — 2026-12-04

### New

- **Paste in the terminal with Ctrl+V** on Windows and Linux too (and Ctrl+Shift+V,
  Shift+Insert; ⌘V on macOS). The keys are yours to change in Settings › Shortcuts (Paste in
  Terminal): remove Ctrl+V to give it back to the shell.
- **A right-click menu in the terminal**: Copy, Paste and Clear Terminal, each with the keys
  it really has.

### Fixed

- "Image saved" no longer stays on the image: it shows a moment, fades, and the image's size
  and format come back, the pill gliding to its new width.
- Switching back to the editor with Alt+Tab no longer opens the menu (Windows).
- Pasting from the keys in the terminal at the bottom happens at once, before what you type
  next.

## 1.0.0-beta.37 — 2026-12-04

### New

- **HTML preview.** An `.html` file shows your installed browsers in its corner, each with
  its mark: one click opens the page in it. **Open In › Preview here** shows the page beside
  its code, by the app's own Chromium engine or the system's. Scripts can be turned on or
  off, the page reloads when you save, and a ↻ button reloads it by hand. CDNs and fonts
  load as they would in a browser.
- **Open In ›** on any page, in the tree's, the tab's and the editor's menus: the default
  browser, then each browser found on the computer (macOS, Windows, Linux).
- **Page previews can sleep** when left alone, as draw.io tabs do (Settings › Tools › Page
  Preview, off by default): the page lets go of its memory, its picture stays, and a click
  brings it back.

### Fixed

- Dropdown lists (in Settings and elsewhere) no longer show half transparent for a second
  or two when they open.
- In Split, the Editor / Split / Preview bar no longer covers the find bar.
- The series settings of a chart show their × again.

## 1.0.0-beta.36 — 2026-12-04

A release that rebuilds how the editor is made, without changing what it does.

### Faster

- **Big files with word wrap stay smooth while you resize.** A new width no longer re-wraps
  the whole file; only the lines on screen are wrapped. Each width now costs about 0.17 ms
  instead of 10.8 ms on a 3 MB file. The same holds in the comparison, a commit's changes
  and an HTTP response, which also no longer re-wraps its body as it streams in.
- **Typing, dragging, opening the terminal and large comparisons** have no long frames
  any more. Finding the selected word's other places runs off the window's thread.
- **One budget for background work:** named pools, priorities, and a guard so a stuck
  task never blocks the rest.

### New

- **Turn modules on and off without restarting** (Settings › Modules › Apply now).
- **Animations:** panels slide, lists and completion appear, notifications arrive, folders
  unfold, tabs slide, and search results come in row by row. All of it can be turned off
  in Settings › Animations.
- **The Wrap switch in the status bar** shows for every view whose text wraps (a
  comparison, a diff, a response, the log, query results), not only for files.
- **Text transforms (Change Case and more) in every text field**, not only in the editor.
- **Menus follow what you selected**; the project tree has a richer menu; Markdown tables
  can be shown as charts.
- **Analyze Size** on a file measures just that file; **Compare with Local**.

### Inside

- **Every feature is a module** that can be added or removed alone. The app builds and
  runs with none, and no module knows another.
- **Each module has its own layers:** rules, ports and adapters, with views built on
  reactive models. Every view's state lives in a model, and no wait is left without an end.
- **The code tree has four parts:** the kernel, the shared platform, the modules and the
  apps.
- **Tests clean up after themselves**, wait in one shared way, and run on a clock of
  their own.

## Earlier releases

See the [releases page](https://github.com/binary-cube/lumen-ide/releases).
