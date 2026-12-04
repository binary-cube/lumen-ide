# Decorator

## Intent

Add behavior to an object by wrapping it in another that has the same interface, forwards
to it, and does something before, after or instead. Wrappers can be stacked.

## The problem it solves

Some handlers need an extra check, a log line, a cache or a second source, and others don't.
Putting the extra into every implementation duplicates it; a wrapper adds it once,
to whichever object needs it.

## When not to use it

When every implementation needs the extra, put it in the caller or in a default method.
Deep stacks of wrappers are hard to debug (which layer did what?) and each one costs a call
and often an allocation.

## In Rust

A struct holding the inner value (`Arc<dyn Trait>`, `Box<dyn Trait>` or a generic `T:
Trait`) and implementing the same trait, forwarding each method. Generic wrappers compile
to direct calls.

```rust
pub trait Report {
    fn render(&self) -> String;
}

/// Any report, with a title line on top.
pub struct Titled<R: Report> {
    pub title: String,
    pub inner: R,
}

impl<R: Report> Report for Titled<R> {
    fn render(&self) -> String {
        format!("{}\n{}", self.title, self.inner.render())
    }
}

pub struct Plain;
impl Report for Plain {
    fn render(&self) -> String { "rows".into() }
}

// let r = Titled { title: "Sizes".into(), inner: Plain };
```

## In this project

- `Requiring` in `crates/platform/workbench/model/domain/src/host.rs`: wraps an
  `Arc<dyn CommandHandler>`, forwards `enabled`, `run`, `switched`, `when`, and adds what
  the command needs of the window (`requires`), so its menu row is greyed out without a
  project, a repository or a text file.
- `WithIcons` in `crates/platform/ui/render/icons/src/lib.rs`: a `GlyphRasterizer` that
  wraps the text's rasterizer and answers icon keys itself, everything else going to the
  inner one.

## Related patterns

- [Proxy](proxy.md): same shape; a proxy controls access, a decorator adds behavior.
- [Adapter](adapter.md): changes the interface; a decorator keeps it.
- [Composite](composite.md): many children instead of one.
- [Chain of Responsibility](chain-of-responsibility.md): wrappers that may stop the call.
- [Strategy](strategy.md): changes the inside of an object; a decorator its outside.
