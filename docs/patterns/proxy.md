# Proxy

## Intent

Stand in for another object and control access to it: make it only when it's first needed,
fetch it elsewhere, put it to sleep, or check before forwarding. The client uses the
proxy as it would the real thing.

## The problem it solves

A view, an engine or a panel is expensive to make or to keep, and the user may never use
it, or may leave it alone for hours. A stand-in that knows how to make (or remake) the real
object keeps the cost at zero until then.

## When not to use it

When the object is cheap, making it right away is simpler. A proxy adds a state ("made yet?",
"ready yet?") that every caller indirectly depends on; a result that arrives later is better
modeled as a value that is pending than as an object pretending to be there.

## In Rust

An `enum` of "not yet" and "here" (or an `Option<T>` made on first use), or a struct
holding a recipe for the real object and implementing the same trait, forwarding to it
once made.

```rust
pub trait Panel {
    fn paint(&mut self) -> String;
}

/// A panel made only on its first paint.
pub struct Lazy<P: Panel, F: FnOnce() -> P> {
    make: Option<F>,
    made: Option<P>,
}

impl<P: Panel, F: FnOnce() -> P> Lazy<P, F> {
    pub fn new(make: F) -> Self { Self { make: Some(make), made: None } }
}

impl<P: Panel, F: FnOnce() -> P> Panel for Lazy<P, F> {
    fn paint(&mut self) -> String {
        if self.made.is_none() {
            if let Some(make) = self.make.take() { self.made = Some(make()); }
        }
        self.made.as_mut().map(Panel::paint).unwrap_or_default()
    }
}
```

## In this project

- `ToolWindowProvider` in `crates/platform/ui/components/ui-components/src/tools/window.rs`:
  the app holds only the provider (its id, icon, title, dock) for each tool window; the
  panel itself is made on its first show, so nothing exists before the user asks.
- `SleepPart` in `crates/platform/ui/components/ui-components/src/sleep/part.rs`: a heavy
  view left alone is put to sleep (what it holds is let go) and a card stands in its place
  until it's woken.
- `Deferred` in `crates/platform/ui/components/ui-components/src/deferred.rs`: a view's
  action prepared on a worker and handed over when ready; it is closer to a pending value
  than a classic proxy, but plays the same role of keeping slow work behind a stand-in.

## Related patterns

- [Decorator](decorator.md): same shape, adds behavior instead of controlling access.
- [Adapter](adapter.md): changes the interface; a proxy keeps it.
- [Flyweight](flyweight.md): shared values behind handles.
- [State](state.md): "not made / made / asleep" is a small state machine.
