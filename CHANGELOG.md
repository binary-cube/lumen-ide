# Changelog

What changed in each release of Lumen. The full notes of every release, with its downloads,
are on the [releases page](https://github.com/binary-cube/lumen-ide/releases).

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
