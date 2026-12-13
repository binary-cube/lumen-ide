# Corner bar (`corner_bar`)

A small floating bar of icon buttons in an area's top-right corner, over what the area
shows: a preview's **Editor · Split · Preview** switch, and the buttons a module puts over a
file's text (a page's **Preview**, given by a `FileCornerContribution`).

## Look

- The popover's surface (`popup_background` at 94%), rounded (8 px), with the popover's
  border; 22 px from the right edge, 10 px from the top.
- In a short area it never reaches under its edge: it moves up (2 px from the top at least),
  then its buttons get shorter (16 px at least); with less room it isn't drawn.
- Its buttons are the shared ghost buttons (`ds::button`, `ButtonKind::Ghost`, neutral at
  rest), large and 24 px high, side by side, 3 px of room around them. The one that's **on**
  (the mode chosen) is lit.
- An icon that is a **picture** (`icons::Pictures`: what a module found at run time, an
  installed browser's own icon) keeps its colors and is drawn a little larger (17 px), never
  redrawn in the interface's icon style.

## Use

```rust
let buttons = [CornerButton { icon: "view-editor", on: true }, CornerButton { icon: "view-split", on: false }];
let rects = corner_bar::paint((area, scale), &buttons, painter);
// a click or a hover is matched against `rects`, in the same order
```

The caller keeps the rects it got and answers the clicks (a mode chosen, a command run);
the bar draws only. One bar per area: a view with buttons of its own and a module's file
button never show at the same time (the file's buttons show only while the tab has no view).

## Who puts buttons there

- **A preview's tab** (the app): Editor · Split · Preview, then **the view's own**
  (`InTab::corner` → `CornerItem { id, button, tooltip }`). A click is the view's command
  (`Viewer::command(id)`), what it asks done first (a question to the host for what its menu
  will list); a button with `menu` then opens its rows under it (`InTab::corner_menu(id)`).
- **After a preview's own, the file's** (the app): the same buttons a text file's tab shows
  (below), so a page's browsers stay in reach while it's previewed.
- **A text file's tab without a view** (the app, for a module): the buttons of every
  `FileCornerContribution` whose extensions the file has: its icon, its tooltip (with its
  command's shortcut), its command on a click; with `menu` (a `MenuList`), the command first,
  then its rows for the active file under it, a row run by the list; with `rows`, its list's
  rows shown as buttons of their own (each its icon, its label as its tooltip: a page's
  browsers). Nothing of the module is made for it.

## Where it stands

- In Split, in the text's half's corner: a page the system draws goes over anything the app
  draws in its own half.
- Over a page shown alone, its area floats over the page (a hole cut in it where the system
  allows: macOS, Windows), so it stays seen and clickable.
- Not drawn while the find bar is open (it stands there).

