# Chain of Responsibility

## Intent

Pass a request along a list of handlers until one of them takes it. The sender doesn't know
which handler will answer, and handlers can be added or reordered without changing it.

## The problem it solves

A key, a click or an edit command could be meant for a popup, a dialog, a focused field, a
view or the editor underneath. Asking each in a fixed order, and stopping at the first that
says "mine", keeps that routing in one place instead of a chain of `if`s naming every part.

## When not to use it

When exactly one handler is always known, call it directly. A long chain makes it hard to
see who took a request; a request no one takes must be handled on purpose (the end of the
chain says what happens then).

## In Rust

A slice or an array of trait objects walked with `find_map`, each handler returning
`Option<Answer>` (`None`: not mine, go on). The order of the list is the priority.

```rust
pub enum Key { Esc, Enter, Char(char) }

pub trait Layer {
    /// `Some`: taken (and whether anything changed); `None`: pass it on.
    fn key(&mut self, key: &Key) -> Option<bool>;
}

pub struct Popup { pub open: bool }
impl Layer for Popup {
    fn key(&mut self, key: &Key) -> Option<bool> {
        match (self.open, key) {
            (true, Key::Esc) => { self.open = false; Some(true) }
            _ => None,
        }
    }
}

/// The topmost layer first.
pub fn dispatch(layers: &mut [&mut dyn Layer], key: &Key) -> bool {
    layers.iter_mut().find_map(|l| l.key(key)).unwrap_or(false)
}
```

## In this project

- `Overlay::ALL` in `crates/app/app/src/workbench/overlays.rs`: every window over the
  editor, topmost first; each answers the `OverlaySlot` trait
  (`crates/app/app/src/workbench/overlays/stack.rs`), whose methods (`key`, `text`,
  `click`, `drag`, `edit_command`…) return `None` or `false` to pass the event on.
  `crates/app/app/src/workbench/input.rs` walks it with `find_map`.
- The edit commands and the clipboard in `crates/app/app/src/workbench/copy_paste.rs`: the
  window on top first (`overlay_edit`), then the focused field, the bottom view's field,
  the view that has the keys, and the editor last.
- `EditableText::edit_command` in `crates/platform/ui/components/ui-kit/src/editable.rs`
  returns `None` for an id it doesn't know, so the field's own commands go on.
- `RowsLane` in `crates/platform/ui/components/ui-components/src/control/lanes.rs`: a view's rows routed by the view itself take
  their keys as one of its `Controls`; what they don't take (Tab on a tree, → / ← on flat
  lists, a space) goes on to the next part.

## Related patterns

- [Command](command.md): the request passed along is often a command.
- [Composite](composite.md): the chain often follows a path up a tree.
- [Decorator](decorator.md): a wrapper that may forward or stop is a chain of one.
- [Mediator](mediator.md): routes to a known receiver instead of asking in turn.
