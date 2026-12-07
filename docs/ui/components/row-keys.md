# Row keys (`ui_components::row_keys`)

**For:** moving through any rows with the keys, as every list and tree does — ↑ ↓, Home /
End, Page Up / Down, → / ← on folders, ↵ opening, and letters jumping to a name. One place
for what a key does on rows; each area only says what its rows are and does the step.

**Where it's used:** the project tree (its own selection, richer: many rows, an anchor), the
agents' sessions, Structure, the diagrams window (each with a `Cursor`); the other areas
with rows follow (plan 113: `docs/plan/113-navigare-din-tastatura.md`).

## Anatomy

```
 ▾ src            ← closes it            → on an open folder: into its first child
     bin          → opens it             ← on a closed one or a file: up to its folder
     lib.rs       ↵ opens it (the area's meaning: a file into the editor)
   tests
   README.md      "re" typed: here
```

## Options

- **`Rows`** — what the keys need of the rows shown, top to bottom: `len`, `depth(i)` (0 for a
  list), `folder(i)` (`Some(open)` for something that opens, `None` for a leaf), `name(i)`.
- **`step(key, At { current, page }, &rows) -> Option<Step>`** — the step a key takes:
  `Select(i)`, `Unfold(i)`, `Fold(i)`, `Open(i)`; `None` leaves the key to others (at an end,
  a key it doesn't know). Nothing chosen yet: ↓ / Home choose the first row, ↑ / End the last.
- **`Cursor<K>`** — what an area keeps for its keys, by a key of its own (a row's identity: a
  path, a session's id, a declaration's place found again when its outline is made anew):
  `click(row)` (chosen, the keys its), `choose(row)` (from a key), `forget()`, `chosen()`;
  whether it has the keyboard — `follow_focus(ctx.focused)` at each paint (the app's word,
  always right however the keyboard came or went), `take_keys()` when a key reaches it,
  `keyed()`; `hand_over()` after ↵ opened something and `keeps_keyboard()` (its panel's:
  `false` once after it), `keep_keys()` when what ↵ opened took nothing (more rows read); `highlight(&row)` (the chosen row's `RowHighlight`: the accent with
  the keys, grey without; `None` for the others). The keys themselves are never refused by
  it: the app sends keys only to the area that has the keyboard.
- **`scrolled_to((top, height), (scroll, view, max))`** — the least scroll that shows a row
  whole.
- **`is_row_key(key)`** — a key that moves through rows: an area with the keys takes it even
  where it does nothing (↓ on the last row), so it never reaches what's behind the area.
- **`tab_between(key, field_has_keys)`** — Tab (⇧Tab) in an area with a field above its rows:
  the keys go from one to the other (`Some(to_field)`).
- **`TypeAhead`** — `typed(text, (current, now), &rows) -> Option<usize>`: letters typed
  together make a name (case aside) matched from the current row; the same letter again goes
  on to the next row with it; a pause (`TYPE_AHEAD_PAUSE`, 0.9 s) starts a new name; `reset()`
  when the keyboard goes elsewhere. An area with a search of its own (the project tree) starts
  that instead.

## States and interaction

The keys reach the rows only while their area has the keyboard (a click on a row gives it)
and no field of theirs is open: while a new entry's name or a rename is typed, the keys are
the field's (← → move in the text, ↵ confirms, Esc gives up), the rows don't move.

## Where the keyboard is

The panel having the keyboard is outlined by the app, finely, in the theme's accent
(`ds::FocusRing::AREA` around its card): no area draws it itself.

## Accessibility

The step chooses a row; the area's rows tell their selection as they already do (`.key`,
`.index`, a tree's `tree::item`).

## Cost

Nothing kept but the letters typed a moment ago. A step reads only what the area has in
memory: a folder opened with → is read the way a click reads it (off the window's thread).

## Example

```rust
struct Shown<'a>(&'a FileTree);
impl Rows for Shown<'_> { /* len, depth, folder, name from the rows shown */ }

let at = At { current: selected_index, page: view.page_rows() };
match row_keys::step(key, at, &Shown(tree)) {
    Some(Step::Select(i)) => view.reveal(rows[i].id, tree),
    Some(Step::Unfold(i) | Step::Fold(i)) => toggle_dir(rows[i].id),
    Some(Step::Open(i)) => open(rows[i].id),
    None => return false,
}
```

## Don't

- Write an area's own ↑ ↓ ← → handling: give it its `Rows` and take the step.
- Keep a chosen row, a "has the keys" flag or a hand-over of one's own beside it: that's
  `Cursor`; a row shown with a scroll of one's own: `scrolled_to`.
- Let the rows move while a field of theirs is open.
