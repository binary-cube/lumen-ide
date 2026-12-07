# Tree view (`ui_components::tree_view`)

**For:** a tree of any size: a [list-view](list-view.md) over nodes with depths that fold.
The tree keeps which folders are closed and the rows shown; its owner keeps the nodes.

**Where it's used:** the diagram files (plan 116's test zone; the other trees follow).

## Anatomy

```
 │ ▾ 📁 src                     ← guides · chevron · folder icon · name
 │ │ ▸ 📁 bin
 │ │   📄 lib.rs
   📄 README.md
```

The list's rows, with the guides (one per parent level; the chosen row's folder's stronger)
and a folder's chevron. A section that folds is a folder row shown strong (`Row::strong`);
a fixed title is a header row (see [list-view](list-view.md)).

## The source

`TreeSource: ListSource`, the nodes in pre-order:

| Method | Says |
|---|---|
| `depth(i)` | node `i`'s level (the top 0) |
| `is_folder(i)` | node `i` holds others (it folds, even empty) |
| `open(i)` | folder `i` is open, when the source keeps its folds itself (it lists only the nodes of open folders and folds one on `ListEvent::Toggled`: an editor with folds and a filter of its own; its folds slide too: the tree keeps the rows' keys before a fold it reported and slides from them once the source lists again); `None` (the default): the tree keeps them |

## Options

| Option | Default | Effect |
|---|---|---|
| `TreeView::new(ListLook)` | `ListLook::default()` | the list's look |
| `set_folded(key, bool)`, `toggle(key)`, `unfold_all()`, `fold_all(source)` | all open | folders closed by key (a listing again keeps them); "expand all", "collapse all" |
| `reveal(key, source)` | — | "show the current item": the folders on its way opened, it chosen, scrolled into view at the next paint |
| `set_filter(text)` | none | the nodes whose names hold it (case aside) and the folders on their way, shown open whatever their folds; the text found in the accent; a click doesn't fold while filtered |
| `with_filter(Filter { placeholder, nothing, letters })` | none | its own filter field above the rows (the app's search field): Tab between it and the rows, Esc empties it, a key it doesn't use (↑ ↓ ↵) goes on to the rows, its edit commands; letters typed on the rows jump to a name (`Letters::Jump`) or go into it (`Letters::Filter`); "nothing matches" said under it; the chosen row grey while the field has the keys (no edge unless `ListLook::keys_edge` is on). Its owner forwards `follow_focus`, `field_key`, `text_input`, `text_on_rows`, `field_command`, `selected_text`, `cursor_at`, `hover` |
| `begin_new(NewItem { under, folder, icon })` | — | a new node named in its place: its folder opened first, at once (no slide), then the list's empty row with the field under it (see the list's `begin_new`) |
| `ListLook::spring_open` | `None` | a closed folder held under a drag opens by itself (the tree opens it, sliding, at the frame `next_frame` asks for) |
| `press_with((p, PressMods), source)` | — | a press with ⌘ / ⇧ (the list's `ListLook::multi`) |
| `list()` / `list_mut()` | — | everything the list offers (the chosen row, the scroll, a drop target, a row edited) |
| `Preset<K, P: TreePreset<K>>` | — | a tree made one way, said once (a factory method): a view whose tree has a look of its own names a preset (`fn made() -> TreeView<K>`), its field a `Preset` — `Default`, read as the tree (`Deref`) — never a wrapper of its own |

## States and interaction

- **Keys** as every tree: ↑ ↓ through every row (a parent isn't skipped), ← up to the
  folder then closing it, → opening it then going in, ↵ on a folder folding it and on a
  leaf opening it, letters jumping to a name.
- **A click** on a folder folds it (and chooses it), on a leaf opens it.
- A fold the tree does itself, sliding (`tree::Unfold`: the rows below move, the new ones
  come out from under their folder, the ones a closing folder held go back under it — copied
  once at the fold, only as many as the list's height shows, let go when it settles, so a
  folder at the end of a list slides too, and a source keeping its folds no longer has to
  list them); its owner hears it as `ListEvent::Toggled` and asks for
  frames while `is_animating` (or asks `frame_deadline()`: now while it moves, else
  `next_frame`). A filter or a new listing doesn't slide.
- `click_with((p, mods), source)`: a click its owner routes itself, ⌘ / ⇧ choosing more rows (`ListLook::multi`) — the project tree's panel, with its own search and drag of entries.
- **The keys of rows a view routes itself**: a view whose clicks are its own hits gives the rows the keyboard with the part `control::RowsLane` — focused when a row is clicked (the row chosen: `list_mut().choose(key)`), it takes ↑ ↓, Home / End, Page Up / Down, → ←, ↵ and letters, and the view hands them to `key` / `typed`; so they never go to a field or a list beside (the Git window's places, the log's branches). `RowsLane::new(&mut asked)` is a tree's lane (`RowsAsked::Key(key, reach)`, `Text`); a `LaneLook` adds what other rows need — `keeps_tab` (Tab written down for the view), `flat` (→ / ← left to the others), `any_text` (a space too: the commit screen's lists, a space staging the file).
- `folding(key, source)`: a folder its owner folds by its own routing (a click it took
  itself), its source keeping the folds — the rows slide all the same. A fold the owner
  declines (it lists the folder as it was: searching, every folder shows open) slides
  nothing, then or at a later listing.
- `node_at(p)`: the node under `p` as its place in the source (an owner finding its own row
  without comparing keys); `key_at(p)` its key.
- `press` / `drag` / `release` as the list's (a drop, a click folding); the field first when
  it has one.

## Accessibility

Each row a tree item with its level and whether it's open (a leaf: neither).

## Cost

The rows shown are worked out once per (source's generation, folds): one pass over the
nodes, never per frame; they're held as 8 bytes a row shown (its place in the source).
Only the rows in view are drawn (a tree of 100 000 nodes draws ~11, wherever it's scrolled).
Measured (release, 2026-12-05, a million nodes): the rows shown worked out in ~2.6 ms (all
open), again after a fold ~3.1 ms; a frame ~5 µs anywhere in it.

The nodes are given in order with their depths (pre-order), not as nested children: a tree
kept that way (the project's, a catalog's) gives it as it is, the rows shown are one walk
with no allocation per node, and a node's place is a number.

## Example

```rust
impl TreeSource for Entries<'_> {
    fn depth(&self, i: usize) -> usize { self.entries[i].depth }
    fn is_folder(&self, i: usize) -> bool { self.entries[i].is_dir }
}
self.tree.paint(&mut pen, (bounds, &source));
match self.tree.click(p, &source) {
    Some(ListEvent::Opened(path)) => open(path),
    Some(ListEvent::Toggled(dir)) => self.current = Some(dir),
    _ => {}
}
```

## Don't

- Keep the folded folders or a list of visible rows beside it: they're its own.
- Hide nodes by removing them from the source: fold them.
