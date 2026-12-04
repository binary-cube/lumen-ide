# Prototype

## Intent

Make new objects by copying an existing one instead of building them from scratch. The copy
starts with the original's state and is then changed independently.

## The problem it solves

Building an object is expensive, or its exact configuration is known only at run time, and
you need another one like it: a snapshot of a large text for a background thread, a
configured value to vary.

## When not to use it

When construction is cheap and explicit, a constructor tells the reader more than a copy.
Deep copies of large graphs cost memory and time; if the copy is never changed, share it
(`Arc`) instead.

## In Rust

`Clone` is the prototype protocol: `#[derive(Clone)]`, or a hand-written `clone` when a
field needs care. For trait objects, a `fn box_clone(&self) -> Box<dyn Trait>` method.
Persistent data structures (a rope, `Arc`-shared nodes) make the copy O(1).

```rust
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Shape {
    pub points: Arc<[(f32, f32)]>, // shared, so cloning is cheap
    pub color: u32,
}

impl Shape {
    /// The same outline in another color: a copy, then one field changed.
    pub fn recolored(&self, color: u32) -> Self {
        Self { color, ..self.clone() }
    }
}

pub trait Tool {
    fn name(&self) -> &str;
    fn box_clone(&self) -> Box<dyn Tool>;
}
```

## In this project

Rarely needed as a pattern of its own: `Clone` covers it. Where it matters:

- `TextBuffer::snapshot` in `crates/platform/code/document/domain/src/domain/buffer.rs`
  returns a `TextSnapshot`, an immutable O(1) copy of the rope, so work on other threads
  (parsing, indexing) reads the text without blocking editing.
- `Ports` in `crates/app/app/src/workbench/ports.rs` is "cheap to clone": each window's
  workbench gets a copy of the same set of adapters.

## Related patterns

- [Memento](memento.md): a saved copy of state, to go back to.
- [Flyweight](flyweight.md): shares instead of copying.
- [Factory Method](factory-method.md): the alternative way to make new objects.
