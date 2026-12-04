# Command

## Intent

Turn a request into a value: something that can be named, bound to a key, put in a menu,
queued, run later, or undone. The sender holds the value; it doesn't know how the work is
done.

## The problem it solves

The same action is reachable from a menu, a shortcut, the command palette and a button,
and must be greyed out when it can't run. Separately, edits must be undone and redone in
order. Both need the action as a thing, not as a function call buried in a click handler.

## When not to use it

A button whose action has no other entry point, no undo and no enabled state needs a
closure, not a command type. Undo through commands needs each command to know its inverse;
where that's hard, saving the state before (a snapshot) is simpler.

## In Rust

An id (a newtype over `&'static str`) plus a trait with `run` (and `enabled`, ...)
registered against it; or a data value (a struct or `enum`) applied by a function that
returns the inverse value for undo.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CommandId(pub &'static str);

pub trait Handler: Send + Sync {
    fn enabled(&self, _doc: &Doc) -> bool { true }
    fn run(&self, doc: &mut Doc);
}

pub struct Doc { pub text: String }

/// An edit as data: applying it gives back the edit that undoes it.
#[derive(Debug, Clone)]
pub struct Insert { pub at: usize, pub text: String }

impl Insert {
    pub fn apply(&self, doc: &mut Doc) -> Remove {
        doc.text.insert_str(self.at, &self.text);
        Remove { at: self.at, len: self.text.len() }
    }
}

#[derive(Debug, Clone)]
pub struct Remove { pub at: usize, pub len: usize }
```

## In this project

- `CommandId` in `crates/platform/workbench/commands/domain/src/lib.rs` and
  `CommandHandler` in `crates/platform/workbench/model/domain/src/host.rs`: a module
  contributes a `CommandContribution` (id, label, shortcuts, handler); menus, keys and the
  palette run it by id. `ANALYZE` in `crates/modules/project/folder-sizes/src/lib.rs` is one.
- `Transaction` in `crates/platform/code/document/domain/src/domain/edit.rs`: a set of
  edits as data; `apply` returns its inverse, which the document's `History`
  (`crates/platform/code/document/domain/src/domain/history.rs`) keeps for undo and redo.
- `TextTransform` in `crates/kernel/kernel/src/transforms.rs`: each transform has an `id`
  that is also the command a field and the editor run it by.

## Related patterns

- [Memento](memento.md): undo by saved state instead of by inverse command.
- [Chain of Responsibility](chain-of-responsibility.md): routes a command to who takes it.
- [Strategy](strategy.md): a command's handler is a strategy for "what this does".
- [Decorator](decorator.md): wraps a handler with extra checks.
