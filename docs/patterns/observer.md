# Observer

## Intent

Let objects subscribe to another's changes and be told when they happen, without the
subject knowing who listens.

## The problem it solves

A file is saved: the index, the version-control status, the framework detection and the
tree each want to know. The saver should not call each of them, nor even know they exist.
In the other direction, a view must redraw when its model's state changes, without polling
every field.

## When not to use it

When there is one listener that always exists, a direct call is clearer. Handlers that run
synchronously on the publisher's thread must be cheap; long work goes to a queue. A
subscription not ended leaks, so tie it to the listener's lifetime.

## In Rust

A bus holding `Arc<dyn Fn(&E)>` handlers per event type, a subscription value that
unsubscribes on `Drop`; or, for a model and its views, generation stamps compared at read
time instead of callbacks.

```rust
use std::sync::{Arc, Mutex};

pub struct Saved { pub path: String }

type Handler = Arc<dyn Fn(&Saved) + Send + Sync>;

#[derive(Clone, Default)]
pub struct Bus {
    handlers: Arc<Mutex<Vec<Handler>>>,
}

impl Bus {
    pub fn subscribe(&self, f: impl Fn(&Saved) + Send + Sync + 'static) {
        if let Ok(mut list) = self.handlers.lock() {
            list.push(Arc::new(f));
        }
    }

    pub fn publish(&self, event: &Saved) {
        // Copied out, so no handler runs under the lock.
        let list = self.handlers.lock().map(|l| l.clone()).unwrap_or_default();
        list.iter().for_each(|h| h(event));
    }
}
```

## In this project

- `EventBus` in `crates/kernel/kernel/src/event.rs`: typed events (`DomainEvent`),
  `subscribe` returning a `Subscription` that ends when dropped. Each project has its own
  bus, so another project's work never reaches it. `FileSaved`
  (`crates/platform/code/document/domain/src/events.rs`) is published in
  `crates/app/app/src/workbench/saving.rs` and followed in, among others,
  `crates/app/app/editor-services/src/project_disk.rs`.
- `Tracked` and `Derived` in `crates/kernel/reactive/src/tracked.rs` and `derived.rs`: a
  model's value carries the generation it was written at; a view or a derived value compares
  stamps and recomputes only when they differ, a pull-based observer with no callbacks.

## Related patterns

- [Mediator](mediator.md): events are one of the four ways modules meet.
- [Command](command.md): an event says "it happened"; a command says "do it".
- [State](state.md): a change of state is often what's observed.
