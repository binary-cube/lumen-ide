# Memento

## Intent

Capture an object's state as a value, without exposing its insides, so the object can be
put back in that state later.

## The problem it solves

Undo in a text field, putting a tab back as it was when a project reopens, reverting a
refactoring: each needs "what it was" saved by the owner and handed back to it, while the
keeper (a history, a session file) never looks inside.

## When not to use it

When states are large and changes small, saving whole copies wastes memory; record the
change and its inverse instead (Command). A memento kept for ever must be bounded.

## In Rust

A type (or a private tuple, or a `String` for what's persisted) the owner makes and
consumes; its fields private to the owner's module, so only the owner can read it back.
`Clone` makes taking one trivial; a bounded `Vec` or `VecDeque` holds the history.

```rust
pub struct Field {
    text: String,
    caret: usize,
    undo: Vec<Saved>,
}

/// What the field was: opaque outside this module.
pub struct Saved {
    text: String,
    caret: usize,
}

/// How many steps are kept.
const STEPS: usize = 100;

impl Field {
    pub fn type_str(&mut self, s: &str) {
        if self.undo.len() == STEPS {
            self.undo.remove(0);
        }
        self.undo.push(Saved { text: self.text.clone(), caret: self.caret });
        self.text.insert_str(self.caret, s);
        self.caret += s.len();
    }

    pub fn undo(&mut self) -> bool {
        let Some(saved) = self.undo.pop() else { return false };
        (self.text, self.caret) = (saved.text, saved.caret);
        true
    }
}
```

## In this project

- `History` in `crates/platform/ui/components/ui-kit/src/text_input.rs`: a field's undo
  and redo stacks of `Snapshot`s (its text and selection before an edit), bounded by
  `HISTORY`, and never kept for a secret.
- `InTab::memento` in `crates/platform/ui/components/ui-components/src/capabilities/mod.rs`:
  a restorable view says what it needs to be made again; the session keeps that string and
  gives it back in `Restored::memento`
  (`crates/platform/ui/components/ui-components/src/viewer/actions.rs`).
- `Undo` in `crates/platform/code/refactor/domain/refactor/src/applying.rs`: the changed files'
  text before a refactoring, and its renames, kept to undo it.

## Related patterns

- [Command](command.md): undo by inverse operations instead of saved states.
- [Prototype](prototype.md): a memento is often a copy.
- [Iterator](iterator.md): a position saved and resumed.
- [State](state.md): a state value is easy to save as a memento.
