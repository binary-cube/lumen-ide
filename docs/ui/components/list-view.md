# List view (`ui_components::list_view`)

**For:** a list of rows with icons, labels and decorations, as long as it needs to be: only
the rows in view are laid out and drawn, the keys, the mouse, the scroll and its bar wired
once. The ground every row list stands on; [tree-view](tree-view.md) is the same list with
depths that fold.

**Where it's used:** the diagram files, the data sources' window, the Database panel and the Git Log's branches
(through `TreeView`; plan 116 moves the other lists and trees onto it, zone by zone).

## Anatomy

```
 ▸ 📁 Connections        ‹detail›        2   PROD   ← icon · label · detail · decorations
   🐘 orders                                12        (columns aligned over the rows in view)
```

- The row's highlight (`ds::RowHighlight`: chosen, under the mouse, a drop target).
- A tree's guides, chevron and icon (`tree::EntryLayout`, `tree::entry_icon`).
- The label (strong or muted, ellipsized) and a muted detail after it, while there's room.
- Up to four decorations from the right (`Decoration::Badge`, `Count`, `Text`; `Bar { share, color, width }`: a bar of an entry's part, its width the owner's — a folder's sizes), each
  column as wide as its widest in view, so they line up.
- A title between rows (`Row::header`: REMOTES): small, muted, strong, never lit or chosen,
  passed over by the keys (`row_keys::Rows::selectable`).
- Rows pinned at the top (`ListSource::pinned`: All branches, HEAD): they stay while the
  rest scrolls under them.
- The shared scrollbar along the right edge of the part that scrolls (`EdgeScrollbar`).

## The source

Its owner keeps the rows; the list reads them through `ListSource` (nothing copied):

| Method | Says |
|---|---|
| `generation()` | changes whenever the rows change (what's worked out from them is kept under it) |
| `len()`, `key(i)` | how many, row `i`'s key (kept for the chosen row, a drop target, a row edited) |
| `is_key(i, key)` | row `i`'s key is `key` (default: `key(i) == key`): painting asks it of every row shown, so a source whose keys own text (a path, a branch's name) compares in place instead of making a key per row per frame; such a source checks it agrees with `key` in its tests (`keys_disagree(source)` → `None`) |
| `row(i)` | a `Row`: `label`, `icon` (`RowIcon::None / Icon / Folder / Sign` — a sign's badge in the icon's place, `ds::Sign`: a file's change, `Sign::of_change`), `check` (a checkbox before the icon, ticked or not: in a leaf's chevron place, before a folder's chevron; `check_locked` draws it off limits — decided by a folder above it, a click still `Checked` for its owner to weigh; a click on it is `ListEvent::Checked(key)`, nothing chosen — its owner ticks it; `check_at(p)` / `checks_drawn()` for an owner routing its clicks), `detail`, `strong`, `muted`, `current` (the label in the accent: the branch checked out), `kind` (`Item`; `Header`: a title, never chosen (one that folds — its source says it's a folder — shows, folded, a chevron on its right), holding the top-level rows under it up to the next — a row dropped on it or beside them goes into it; `Note`: a muted line, never chosen — a list with nothing in it), `mark` (a colored mark down its start: the color it was given), `flag` (a dot after the label: changes not saved), `color` (the label in a color of its own: an error's, a quieter one; over `current` and `muted`), `tint` (its fill at rest in a color of its own, under the chosen row's highlight: a color label), `lit` (what's in force besides the row chosen — the branches a log shows: the accent's faint fill), `icon_dot` (a dot on the icon's bottom right corner, ringed in what's under it: a session open or failed), `lead` (a mark before the icon, `Lead::Dot` — a session not read yet — or `Lead::Swatch`, a small rounded square in the color of what it stands for elsewhere: a chart's slice, the list its legend), `dimmed` (the icon at half its alpha: a remote file not brought yet), `cut` (where a label too long is cut, `LabelCut`: `End`; `FileName` — in its middle, its extension kept, `long_na…me.php`, also `.file_name(true)`; `Path` — its folders first; `Start` — its end kept, folders folded onto one row), `found` (the bytes where a search's letters start, drawn in the accent while the label isn't cut: a fuzzy search's; empty: what the tree's filter matched), `struck` (the label struck through: a file deleted), `detail_color` (the detail in a color of its own: a failure's note), `after` (a small icon right after the label, 12 px, 6 px from it: where a remote copy stands — a cloud, a conflict; found with `after_at(p)` for its tooltip), `quiet` (the label's alpha while the row isn't chosen: rows quieter than their folder's), `subtitle` (a second line under the label, small and muted — a project's path; `subtitle_code` sets it in the code font: a line of code found; the label then sits above the row's middle, its detail and tags on its line; give the row the height two lines need), `height` (its own height, logical pixels, read with `ListLook::own_heights`), `icon` also `RowIcon::Avatar { name, color, size, mark }` (a name's solid avatar in the icon's place, as large as asked, centered on the row, a sign on its corner: `ds::AvatarMark`) and `RowIcon::Glyph { text, color }` (a letter standing for its kind — `ƒ` a function, `C` a class — in the code font, centered in the icon's place: a file's declarations) and `RowIcon::Word { text, color }` (a short word in the icon's place, in its color, in the small code font, bold, taking at least a column's room so the labels after the short ones line up: a request's method; the drag's card shows it as its tag), `code` (the label in the code font, a half point smaller: a declaration's signature; its detail stays the UI's small font), `tags` (badges right after the detail or the label, left to right — `tags_first`: right after the label, the detail after them, the label leaving them their room (a file's name, the line found, its folder): what the row is — a version kept on a save, the one matching the file; one that would reach the decorations isn't drawn), `decorations` (`Decorations`, up to `MOST_DECORATIONS` (5), held in the row: a source makes them as it's asked, nothing kept; `.decorations(&[…])` takes a slice too; `Decoration::Tinted { text, color }` a short text in a color of its own (`↗1`); `Decoration::Sign(sign)` a sign's badge (`ds::sign_badge`: a file's change, `RowLook::change`); `Decoration::Button { text, tone, hovered }` an action on the row as a soft button (Revert: shown on the row chosen or under the mouse, found by its owner with `decoration_at`); `Decoration::Icon { id, color }` an icon in a color (a service that failed: the danger's alert; found with `decoration_at` for its tooltip); `Decoration::Ghost { icon, on, hovered, shown }` an icon's transparent button (a favorite's star: muted at rest, in the accent while `on` — its owner says so for a star under the mouse too —, its hover fill while `hovered`; not `shown`, its room kept and nothing drawn, so the titles don't move when it shows; found with `decoration_at`); `Decoration::Dot(color)` a small dot (a terminal's program running); `Decoration::Busy` a spinner turning by the clock (a service running: its owner says it's loading, so frames come at the loader's pace); `Decoration::Empty` keeps its column with nothing in it, so the next ones line up — PROD in one column whether a row has a count or not; a column empty on every row takes no room, and a label reaches up to its own last decoration) |
| `pinned()` | how many rows at its start stay at the top (default 0) |

A row borrows from the source; only the rows in view are asked. What a row is drawn with
(the icons, the palette) a source gets while painting as one `RowLook { icons, palette }`
(`icon(name, color)`, `icon_toned(name, accent)`, `change(state)`), `None` elsewhere (the
keys and the mouse read no look).

## Options

| Option | Default | Effect |
|---|---|---|
| `ListLook { row_height, indent }` | 28, 16 (`ROW_HEIGHT`, `INDENT`; roomier rows with badges `ROOMY_ROW_HEIGHT` 30, trees of short names `NARROW_INDENT` 14) | a row's height and a level's indentation (logical pixels); the indentation narrows when the deepest level in view would take more than half the width (`MOST_INDENT`) |
| `ListLook::keys_edge` | off | the chosen row's edge in the accent while the list has the keys (`RowHighlight::keyed`), never under a field being renamed; off for every list unless its owner turns it on (the card's ring says the card has the keys, the chosen row's fill — accent or grey — which row and whether the rows or a field above them have them) |
| `ListLook::active_guide` | on | a tree's chosen row's folder's guide drawn stronger (`indent_guide_active`) |
| `ListLook::reorder` | off | a row dragged may go before or after another (`DropInto::Before` / `After`: a folder's top or bottom quarter, a leaf's half; never after an open folder — that's into it), an accent line between the rows at the row's depth; for owners that keep an order of their own |
| `ListLook::spring_open` | `None` | a closed folder held under a drag opens by itself after this long (`SPRING_OPEN`, 600 ms, the usual); `next_frame` asks for the frame it's due at |
| `ListLook::rest_after` | `None` | a row chosen by the keys is told once the keys rest on it (`take_rested`, on `ListView` and `TreeView`): at once after a quiet moment this long, otherwise this long after the last key, so only the last of a quick run is told (`REST_AFTER`, 120 ms, the usual); a press forgets it, `next_frame` asks for the frame it's due at. A list of files uses it to show the file rested on (below) |
| `ListLook::header_height` | 28 (`HEADER_HEIGHT`) | a title's height in every list, whatever its rows': while the same as the rows', a row's place is a multiple (nothing kept); when not, the rows' tops are summed once for the rows shown and found by halves |
| `ListLook::label_room` | `None` | the label's room a row's decorations leave at least (logical pixels): one that would take more isn't drawn, nor those after it — a folder's mark and note yield to its name (the project tree: 90) |
| `ListLook::bar_hides` | off | the scrollbar shown only while it scrolls or the mouse is near it |
| `ListLook::headers` | `HeaderLook::default()` | how titles look and answer: `font` (−1.5 below the UI's), `pad` (14, before the text), `text_top` (0: room above the text, which is centered below it — a title parting two sections, its highlight starting halfway into that room), `chevron_always` (off: a title that folds shows its chevron only folded; on, open too), `chosen` (off: the keys pass over titles; on, a title that folds is chosen by the keys and a click, ↵ / ← → / a click fold it). A title's decorations (`Row::decorations`) are drawn before its chevron, right to left, found with `decoration_at` (a section's "New group"). Uppercase titles are given uppercased by their source (made once, not per frame) |
| `ListLook::own_heights` | `false` | rows may say their own height (`Row::height`, logical pixels: rows of several kinds, one on two lines); the tops are summed once per generation of the rows shown and found by halves; a folder opening or closing slides by its block's height. Off, every row is `row_height` (titles `header_height`) and nothing is walked |
| `ListLook::bar_by_owner` | `false` | no scrollbar of its own: the owner scrolls a larger whole the rows are part of (the Structure panel's sections above its outline) and draws one bar for it, giving the rows their part of its offset each paint (`scroll_to`, the rows' area starting where they do, or at the owner's top once scrolled past it); `content_height()` tells their height for the owner's sum |
| `ListLook::bar_beside` | `None` (over the rows' right edge) | the scrollbar in a lane this wide right of the rows (logical pixels: rows as cards, the bar in the page's margin; the owner leaves that room — a file's versions, 14) |
| `ListLook::icon_room` | `true` | room kept for a chevron and an icon before each label; off, plain rows start their labels at the row's padding (a file's versions) |
| `ListLook::detail_from` | `None` | with `aligned_details`, the details' column at least this far from the labels' start (logical pixels: short labels, ages, keep their dates apart — 150) |
| `ListLook::rest_fill` | `None` | every row a faint card at rest, its fill the text's at this alpha (a list of separate entries: a file's versions, 0.02) |
| `ListLook::row_gap` | `None` (a hairline above and below) | the room between two rows' highlights (logical pixels: separate cards, 4) |
| `ListLook::row_inset` | 8 (`tree::ROW_INSET`) | the room on each side between the list's edge and a row's highlight (logical pixels): less where the rows reach their card's edges (the commit's files: 4) |
| `ListLook::snug_field` | off | the field naming a row fitted to it: corners 5, 6 before its text |
| `ListLook::aligned_details` | off | the details of rows next to each other at one level start in one column, after the widest of their labels, in view or not: it doesn't move while the list scrolls (a table's columns and their types); moved left where the width leaves it too little room, a label passing it keeping its detail right after it |
| `ListLook::fold_by_chevron` | off | a click on a folder's row chooses it (`Chosen`), only its chevron folds it (`Toggled`; → / ← too) |
| `ListLook::multi` | off | several rows chosen: ⌘ / Ctrl+click adds or takes one out, ⇧+click chooses the run from the last row clicked (titles passed over); a plain click, a key or a letter leaves one. `press_with((p, PressMods), source)`, `selection()` (the keys' row first), `is_selected`, `clear_selection`; the others drawn with the chosen fill. A row dragged is `Dropped::from`: if it's among the chosen, its owner moves `selection()` |
| `begin_edit(key, text)` | — | the row's label edited in its place (the shared field's look, all selected): `edit_text`, `edit_key` → `EditKey::{Ignored, Taken, Done(Renamed)}`, `cancel_edit`, `field_mut` (its edit commands); Esc gives it up; a press elsewhere, a drag or the keyboard leaving keep the name as ↵ would (`leave_edit`, an empty one given up): its owner takes it with `take_left_edit()` and applies it as ↵'s; `finish_edit()` ends it so from code. In a tree with a filter field, the name takes the keys from it (one caret only), and a press on the field leaves the name |
| `begin_new(NewItem { under, folder, icon })` | — | a new row named in its place: an empty row with the field after its folder, one level deeper (`under: None`: first after the pinned rows), the rows after it a row lower, scrolled into view; ↵ → `Done(Created { under, name, folder })` (its owner checks the name and makes it), Esc gives it up; `new_item()` |

## States and interaction

- **The row chosen and the keys** are a `row_keys::Cursor` (`chosen`, `choose`, `cursor`,
  `cursor_mut`, `focus_lost`, `keeps_keyboard`): its highlight is accent while the list has
  the keys, inactive otherwise.
- **Keys** (`key`): ↑ ↓, Home / End, Page Up / Down, letters jumping to a name (`typed`),
  ↵ opening; the chosen row kept in view.
- **Mouse**: `press` (the bar's thumb, or a row: a click once released), `drag(p, source,
  accepts)` (past 4 px a row is dragged: where it would go — the folder under the mouse, a
  leaf's own folder, `DropInto::Top` below the rows — lit when `accepts` allows it, the row
  drawn by the mouse with `drag_card`, the rows scrolling by themselves near the top or
  bottom edge), `release` → `Released { held, event }` (a drop, or a click's event); `click`
  (`click_with((p, mods), source)`: one its owner routes itself, ⌘ / ⇧ choosing more rows),
  `hover` / `hover_out`, `scroll(dy)`; `drop_target()`.
- **Motion**: a tree's fold slides its rows (`tree::Unfold`); the list asks for its
  own frames while it's drawn (a fold sliding, a drag scrolling at an edge: now; the bar
  fading, a folder under a drag due to open, a row rested on: at their time); its owner
  says nothing of them.
- **What happened** comes back as a `ListEvent`: `Chosen(key)`, `Opened(key)` (the keyboard
  then handed to what opened), `Toggled(key)` (a tree's folder), `Dropped { from, into }`,
  `Renamed { key, name }` (the owner checks the name and renames), `Created { under, name,
  folder }` (the same, for a new row).
- `offset` / `scroll_to`, `key_at(p)`, `drawn()` (the rows drawn last), `icon_at(p)` / `icons_drawn()` (a row's icon under the mouse and where: a tooltip's anchor), `decoration_at(p)` / `decorations_drawn()` (a decoration under the mouse: its row, which, where), `on_bar(p)`, `cut_at(p)` (a label cut short under the mouse: its row and where — its whole text in a tooltip), `after_at(p)` (the icon after a label), `set_drop_target(key)` (lit from elsewhere: a file dragged from another window), `select_also(keys)` (more rows chosen at once: ⌘A over what's shown; with `clear_selection` and `choose`, what an owner keeping the choice itself tells the list when it changes), `reveal(n)` (a row its owner moved to by its own keys, scrolled into view); `reveal_later(n)` the same once the rows are laid out at the next paint: rows listed anew), `set_opacity(o)` (the list drawn at its owner's opacity: a panel appearing; what it drew is faded once drawn, `render_api::Scene::fade_since`), `appear_rows(now)` / `rows_appearing(now)` (a new list's rows appearing one after another, `anim::Stagger`; frames wanted while they do); a field naming a row: `begin_edit` (all selected) or `begin_edit_with(key, field)` (prepared by its owner: a file's stem selected), `NewItem::hint` (what an empty new row's field says), `set_edit_error(Some(why))` (a name refused: its field red — in a theme without colors too, `Palette::alarm` — and why in a tip under it, over the rows, until it's fine again (`None`) or the edit ends; the keys stay the field's, so the writing goes on); a view routing presses by its parts takes the list's scrollbar as the part `control::ListBar`.

## A list of files: browsed, kept

A list whose rows are files (the project tree, the diagrams, a refactoring's places) opens
them as [interaction](../interaction.md#opening-a-file) says: a click asks for the file
provisional, a double click or ↵ kept, a row rested on from the keys a glance. The list
only gives the events; its owner asks the app:

```rust
// The look: the rows rested on are told.
let look = ListLook { rest_after: Some(list_view::REST_AFTER), ..ListLook::default() };

// press: the clicks kept for the click that follows
self.clicks = clicks;
// a click (Opened): one browses, two keep
let asked = FileOpening::of(path).opening(Opening::of_clicks(self.clicks));
// ↵ (Opened from the keys): kept
let asked = FileOpening::of(path);
// poll: a file rested on, once no other action is waiting (a folder shows nothing)
if self.action.is_none()
    && let Some(path) = self.tree.take_rested()
{
    self.action = Some(open(FileOpening::of(path).glance()));
}
// (the rest's due time: the list asks for its frame then, and the views are polled)
```

A glance never takes the keys from the list, and opens nothing while the provisional tabs
are turned off (the app decides; the list never reads the setting).

## Accessibility

Each row is told as a tree item (`tree::item`): its label, level, open or folded, chosen.

## Cost

Only the rows in view are asked of the source, laid out and drawn (a list of 100 000 draws
the same ~11 rows as one of 20); `drawn` is one `Vec` kept and refilled; a frame drawn again
allocates nothing (tested: counts written on the stack, labels cut short without a copy).
Where the chosen row is and its folder's guide are found once for the rows shown and the
choice, never per frame. A source answers `row(i)` from memory: never a read or a format per
frame. Measured (release, 2026-12-05): a frame of ~29 rows at scale 2 ~5 µs, the same
scrolled to row 600 000 of a million.

## Example

```rust
impl ListSource for Entries<'_> {
    type Key = PathBuf;
    fn generation(&self) -> u64 { self.generation }
    fn len(&self) -> usize { self.entries.len() }
    fn key(&self, i: usize) -> PathBuf { self.entries[i].path.clone() }
    fn row(&self, i: usize) -> Row<'_> { Row::new(&self.entries[i].name) }
}
self.list.paint(&mut pen, (bounds, &source));
match self.list.key(key, &source) { Some(ListEvent::Opened(path)) => …, _ => … }
```

## Why a source and not a list of rows

The rows stay where their owner keeps them (a file tree, a connection's catalog, a git
log); the list asks only for the ~30 in view, borrowed. Handing it a `Vec` of DTOs would
copy every row (a million paths) at each change and keep a second copy alive; a source
costs nothing more than the owner's data. An owner with a small `Vec` of its own implements
the source in a few lines over it (as the diagrams window does over its entries).

## Don't

- Keep the scroll, the hover, the chosen row or a bar beside the list: they're its own.
- Copy the rows into it, or build them per frame: the source lends them.
- Draw a row's highlight, guides or a badge by hand around it: add an option to it.
