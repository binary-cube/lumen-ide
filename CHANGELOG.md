# Changelog

What changed in each release of Lumen. The full notes of every release, with its downloads,
are on the [releases page](https://github.com/binary-cube/lumen-ide/releases).

## 1.0.0-beta.55 — 2026-12-30

### Fixed

- **A folder's sizes stay quick however much was measured**: each frame copied everything
  measured under the folder only to draw its first level. With 260,000 entries, drawing the
  view took 10–17 ms a frame; now under 0.01 ms, whatever the folder holds.

## 1.0.0-beta.54 — 2026-12-26

### Fixed

- **On macOS a window no longer flickers between two shades of white** while something in it
  moves (a terminal's program working, a caret), mostly on an external display: the system
  could read the colors of the window's two images differently, one after the other.

## 1.0.0-beta.53 — 2026-12-25

### Added

- **Several projects in one window.** Opening a project is as before, with one more choice:
  **In this group**. The projects then show as squares with their initials on the left, in
  the folder's place (more than four scroll), and a click puts one on screen as you left it.
  Each keeps its own tabs, terminals and servers and goes on working while another is shown.
  Drag a square to reorder it, out of the strip for a window of its own, or onto another
  window's left strip to move it there; its menu does the same. The next start brings them
  back together.

## 1.0.0-beta.52 — 2026-12-24

### Fixed

- **A window that hits an error is opened again in place**, with its project and its files,
  and says so (a button leads to the log's folder); only one that falls again within a
  minute is closed. Before, the window just disappeared.
- **A window no longer closes on a line of text with a paragraph separator** (an invisible
  character some tools write inside a line) followed by right-to-left words, as in the commit
  window: the separator shows as a space.
- **Typing in a large plain text file stays quick** in a project with a framework: in a log of
  60 MB in a Laravel project a key cost 12–21 ms, the whole text copied each time for
  suggestions nobody makes in plain text; now 0.2 ms.
- **An HTTP script that fills its memory with promises** ends soon on every system, saying
  so where the engine can.

### Changed

- **The window no longer waits for the disk** in a few places where it still did: the links
  under ⌘ (Ctrl) in the editor and the terminal, a move's destination, the project tree's
  checks, its delete dialog and its paste are asked in the background, so a slow or network
  disk doesn't make the window stutter.
- **Background work that ends in a burst wakes the window once**, not once for each result.

### Under the hood

- **The code was reviewed against its own rules** and reshaped: long functions split into
  named steps, the components drawn one way (dividers, badges, text sizes and spacings as
  shared tokens, every size named by its role), the disk and the programs of 20 modules
  behind ports. Nothing you see changed: measured before and after on the same machine, the
  frames (0.13 ms at rest), the start (~300 ms), the memory (~150 MB with a project) and the
  GPU's work are the same.
- **Building it is quicker** after a change to a refactoring algorithm: 27 parts rebuilt
  instead of 81 (11–13 s instead of 33–38 s).
- Tests that failed only on a busy machine now wait for what they test.

## 1.0.0-beta.51 — 2026-12-22

### Fixed

- **The HTTP client's scripts** run in an engine with its memory-safety fixes of November
  (a known use-after-free among them, RUSTSEC-2026-0709): a request file from someone else
  is safer to run.
- **A script that runs out of memory** so far that not even an error can be made (its
  promises filling it) says so ("out of memory") instead of ending as if it had succeeded.

## 1.0.0-beta.50 — 2026-12-22

### Fixed

- **A repository made in an open project** (`git init`, a clone into its folder) is found
  at once, or when the window is taken again: its branch shows beside the project's name,
  and the Git window, the changes and the gutter's marks follow it. Before, only reopening
  the project did.
- **Many terminals open**: the app may hold far more files open at once, so a terminal (a
  file, a connection) no longer fails to start with "Too many open files" after a day's
  terminals in several windows (macOS gives a program started from the Dock 256).

## 1.0.0-beta.49 — 2026-12-21

### New

- **Keep awake for a while**: non-stop, for 30 minutes, 1, 2 or 4 hours (its button's menu),
  or between two hours of the day you set (22:00 to 07:00), once or every day. When the time
  is up it turns itself off, and the computer sleeps as its own settings say; while it waits
  for its hours, the status bar says from when.

### Fixed

- **A file written by another program** shows what it holds now when it's open outside the
  project, or with no project open: before, it changed only once the window was taken again,
  or, with no project, never.
- **The databases' list**: the rows' count no longer moves while the list scrolls.
- **A dialog's long title** broken in the middle of a word stays inside the dialog.

## 1.0.0-beta.48 — 2026-12-14

### New

- **The browsers' own icons**, in their colors, in a page's corner and in "Open In ›": read
  from each browser installed (macOS, Windows, Linux).

### Faster

- **Projects writing many files** (an app filling its data folder with thousands): the window
  no longer stutters at each wave. The disk is asked about them in the background, and the
  search for Vue and React components leaves out what `.gitignore` does.

### Fixed

- **A name already taken** for a new file, a folder or a rename: the field turns red (in the
  Monochrome theme too) and says why in a tip under it, while you go on typing. The same for
  the names typed in the HTTP requests' list.
- **The list of browsers** holds only browsers: no terminal that takes links, no copy a tool
  keeps for its tests.
- **`.gitignore` changed**: the file search and the components suggested follow it at once.
- **Sizes**: a long path stays inside the view, scrolled sideways from its last folder, its
  edges faded where there's more; in a narrow tab the bars no longer cover the names.
- **Notes**: a long title no longer runs over the buttons beside it.
- **The Editor / Split / Preview buttons** stay inside a very short editor.
- **A download's progress** for a language server moves from its first bytes.

## 1.0.0-beta.47 — 2026-12-11

### Fixed

- **A table cell's large editor** (a long value, JSON): its text scrolls with the wheel and
  its scrollbar, can be selected with the mouse (a drag, a double click on a word), and a
  right-click on it offers Cut, Copy, Paste and Select All. A right-click no longer opens
  the table's own menu under it, and a JSON value is colored as JSON.

## 1.0.0-beta.46 — 2026-12-11

### Fixed

- **Tables in a short tab** (a database's table over the bottom panel): the line with the
  number of rows no longer covers the WHERE and ORDER BY fields, and the columns' header and
  scrollbar no longer spill over it or onto the divider below the tab.
- **One blinking caret.** A panel's search field no longer shows its caret while the
  terminal or the editor has the keys; only the place you type in blinks.
- **Naming in place** (a new file, folder or note, a rename): clicking elsewhere keeps the name
  you typed, as Enter would; only Esc gives it up.

## 1.0.0-beta.45 — 2026-12-10

### New

- **Rust.** `.rs` files are colored, folded and indented, with their own icon. rust-analyzer
  is offered for download the first time one opens (about 15 MB, once) and then completes,
  shows what a name is, goes to declarations and finds usages; it uses the Rust you have
  installed (`cargo`).

### Fixed

- **Languages answered by a server** (C++, Zig, Lua, Rust) now offer Go to Declaration, Find
  Usages and Rename in the editor's right-click menu once their server is ready.
- **Comparing files:** the buttons over a comparison no longer overlap the title in a narrow
  tab: they move under it, and the names shorten. A change's choices in the middle column no
  longer let the code show through them.
- **Tabs:** the arrow for hidden tabs no longer shows over the first tab's name.
- **Dialogs with three buttons** (a project already open in another window) widen to hold
  them, and stack them in a narrow window: Cancel is no longer cut off.

## 1.0.0-beta.44 — 2026-12-09

### Improved

- **Quicker on Windows.** Selecting with the mouse and scrolling follow the pointer up to a
  frame or two sooner: a frame is handed to the system as soon as it's drawn, with the
  newest position of the mouse, instead of waiting for the screen's next refresh, and frames
  still come at most once per refresh of the display the window is on.

## 1.0.0-beta.43 — 2026-12-09

### New

- **Code templates.** Type an abbreviation and press Tab: its template is written with places
  for the cursor, Tab moving through them. Templates come with the languages, from your own
  global folder and from the project's `templates/` folder; completion lists them with a
  preview of what they write. A window lists them by place and language, edits them, and
  exports or imports them (a `.toml` dropped on it is imported); Settings → Editor chooses
  whether Tab and completion use them. A broken template file is shown as a problem on its
  line.

### Improved

- **Frames are drawn only when something changes.** Every part of the window (a view, a
  panel, a popup, the caret, the status bar) says while it's drawn whether it moves, waits or
  loads, so an idle window draws nothing: less CPU and battery at rest. The caret blinks
  without redrawing the views, and a caret coming back after a while appears in place instead
  of gliding there.

### Fixed

- **"Compare with ›"** on a tab is always a submenu, even with one tab under it, and lists
  only tabs holding a file's text: never an agent's chat, a diagram, the Task Manager or
  another view.
- **A small file never waits behind a very large one**: opening or saving a file while a file
  of hundreds of megabytes is read or written no longer queues behind it, and a closed
  project's background threads end at once.
- The settings close when a button of theirs opens something as a tab.
- Lists drawn half until the mouse moved are drawn whole at once.

## 1.0.0-beta.42 — 2026-12-08

### New

- **Notes.** A notes panel for each project: Markdown notes with a title, several pages,
  folders, colors, labels and pins, and a search (`#label`, `color:red`, `is:pinned`). Notes
  live in the project's own data folder and are read only while the panel is shown. A bar
  over a note's page formats the text and inserts links to other pages.
- **Attachments on notes.** Files pasted at the cursor are attached to the note, a pasted
  image under a name that never overwrites another. Each note lists its attachments in the
  panel: open one in a tab, show it in the file manager, or delete it to free space. Drag an
  attachment or a note onto a page to put a link to it there; a caret shows where it goes
  while you drag.
- **⌘-click (Ctrl-click) on a Markdown link** opens the project file it points to.
- **Provisional tabs.** A file clicked in the project tree opens in a provisional tab (its
  title in italics), which the next file you browse reuses; a double click, Enter or an edit
  keeps it. The arrow keys show the file under the row. The diagrams list, Folder Sizes,
  a remote project's changed files, refactorings and Find Usages browse the same way.
  Turn it off in Settings → Editor.
- **Two new themes:** True Black (pure black surfaces) and Monochrome (light, greys only, code
  told apart by weight and slant).
- **HTTP client:** rename a request or a folder in place (F2), the `{{name.response…}}`
  references to it following.
- **Classes fold in the Structure outline**, and its folds slide smoothly.

### Fixed

- **Typing in a field never triggers a shortcut.** A letter typed in a search or a name
  field (the notes' or the project's search, any panel's) goes into the field, never to the
  view beside it (an image's `b` no longer changes its background).
- **A crash while typing in the welcome screen's filter** is fixed, in every list.
- **Pasting no longer waits a second to show** (macOS).
- **Sessions reopen without blocking**: each tab takes its place at once and its file is read
  in the background.
- **Very long lines** (minified files) are shown whole, read in pieces as you scroll.
- **A large file shortened by another program** (an emptied log) no longer stops the app.
- **Database consoles** open tables on the console's database (Go to Definition, Open Table).
- **The bottom window taking the whole height** no longer has side panels drawn over it.
- Letters typed on a bottom view's rows go to that view, not to the file above; Space works
  in tabs that take the whole keyboard; the tooltip's arrow is sharp at every scale; the
  divider under a table's chart can be seen and dragged.
- Every list and tree in the app now shares one component: the same keys, hover, folds and
  scrolling everywhere.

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
