# What every part does the same way

## The pointer

- A press goes to the topmost part under it. `Press::Held` keeps the pointer: every move
  goes to that part (`drag`) until it's let go (`release`), wherever the mouse is.
- Hover is told on every move (`hover(Some(p))`) and when the mouse leaves (`None`); a
  part says whether what it shows changed (a redraw only then).
- The cursor comes from the part under the mouse (`Pointer` on what's pressed, `Text` on
  text, `ResizeVertical` / `ResizeHorizontal` on a separator).
- A double click is a press with `clicks == 2` (a chart's: all of X again).
- What makes the window go (its close button, its minimize and maximize) acts on the
  release over the button pressed, as the system's own buttons: the press only arms it,
  let go elsewhere it does nothing. A closing asked while the button is still down (a menu
  row run at its press) waits for the release: gone at the press, the window would let the
  release fall on what's under it, another window or program, as a click.

## Keys and focus

- One part has the keyboard (`Controls`' focus); Tab moves it along the parts that take
  it (`focusable`, `in_tab_order`), a part with its own Tab says `keeps_tab`.
- A list or a menu open over a part takes the keys, the text and the commands, whatever
  has the focus (`captures_keys`): ↑ ↓ move, ↵ chooses, Esc closes. What it doesn't use
  goes on.
- Esc closes the innermost thing open (a list, then a find bar, then a modal).

## Opening a file

- **One way:** a view or a panel asks for a file with `ViewerAction::Open(FileOpening)` (a
  panel through `ToolPanelAction::View`), a module through the host with
  `WorkbenchHost::open` (`open_file` is its shorthand, kept). `FileOpening::of(path)` (an
  absolute path), `.at(line, column)` (0-based) or `.written_at(line, column)` (as written,
  1-based: a `file:12:5` link), then how it opens.
- **How it opens** says what the user did, never where the tab goes (the app decides):
  - a click on a row of files, browsing (a list, a refactoring's places, a diagram's
    member): `.provisional()` — its group's provisional tab, the next file browsed taking
    its place;
  - a double click, ↵, or a file asked for itself (a link, a menu's "Open", a jump, a new
    file): kept, the default — its own tab, and a provisional one of the same file kept;
  - a row rested on from the keys: `.glance()` — shown, the keys staying in the list;
    nothing opens while provisional tabs are turned off.
- A list that shows its file in place of itself (a view in a tab, as Folder Sizes) asks
  nothing on the keys: a file opened would hide the list being moved through.
- A provisional tab is kept by a double click on its title, an edit, pinning, dragging it to
  another group, Save As or "Keep Tab Open"; its title is in italics until then.

## Tooltips

- A part's `tooltip(p)` gives a `Tip` (its anchor, its text, its keys). It appears after
  the shared delay; a wide anchor follows the mouse (a chart's reading).
- A button showing only an icon always has one (it's also its name to a screen reader).
- Multi-line tips separate lines with `\n`: the first line names, the next tell values.

## Menus

- A right-click asks the part under it (`menu(p)`); rows come back as the view's commands.
- A menu under a view's own button goes through `Viewer::take_menu`. Menus are the app's
  one component: a module never draws one.

## Scrolling

- The wheel goes to the part under the mouse that scrolls (`scroll`), else to the focused
  one; a part at its end can keep the wheel (`takes_wheel`).
- A scrollbar is always the shared one, wired whole: drawn, hovered, its thumb dragged.

## Popovers

- Placed by `ds::popover_rect(anchor, size, view, PopoverPlace { side, right, gap, margin,
  bottom })`: under its anchor when it fits (the bottom bar's room kept), else over it, or
  always over it (a footer's, the status bar's); `ds::POPOVER_GAP` from the anchor; never
  out of the window, however small.
- Its appearing motion (a few pixels toward its anchor, `anim::Appear`) is its own.

## Modals

- Closed only by ×, Esc or their buttons, never by a click outside; nothing behind them
  gets input while they're open; to a screen reader they're a modal dialog.
- Work under way can't be left: closing is off while it runs.

## A chart (the shared `charts::Chart`)

- The mouse over a category: the column lit, a guide down the plot, every line's dot, a
  tooltip with the category and each series' value in its unit.
- A press on the legend hides or shows its series.
- Over a measured X (a number, a time): the wheel zooms around the mouse, a drag moves
  along it, a double click shows all of it.
