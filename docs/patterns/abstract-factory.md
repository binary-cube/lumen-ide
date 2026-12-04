# Abstract Factory

## Intent

Provide one object that makes a whole family of related objects, so that the parts used
together always come from the same family. Switching the family means switching one value.

## The problem it solves

Several ports must be answered by adapters that belong together (all local, all remote,
all fakes in a test). Wiring each one by hand at every place invites mixing families; one
value that holds or makes the whole set keeps them consistent.

## When not to use it

With a single port, or when no one ever swaps the family, a plain constructor argument is
enough. Each new member of the family touches every factory; with many members that churn
costs more than it saves.

## In Rust

Usually not a trait with many `create_*` methods but a struct of trait objects (or of
closures that make them), built by one constructor per family. Generic code can take a
trait with associated types instead, when the family is known at compile time.

```rust
use std::sync::Arc;

pub trait Store: Send + Sync { fn read(&self, key: &str) -> Option<String>; }
pub trait Clock: Send + Sync { fn now_ms(&self) -> u64; }

/// The ports a service needs, always from one family.
#[derive(Clone)]
pub struct Ports {
    pub store: Arc<dyn Store>,
    pub clock: Arc<dyn Clock>,
}

struct MemoryStore;
impl Store for MemoryStore { fn read(&self, _: &str) -> Option<String> { None } }
struct FixedClock(u64);
impl Clock for FixedClock { fn now_ms(&self) -> u64 { self.0 } }

impl Ports {
    /// The family used by tests.
    pub fn fakes() -> Self {
        Self { store: Arc::new(MemoryStore), clock: Arc::new(FixedClock(0)) }
    }
}
```

## In this project

- `Ports` in `crates/app/app/src/workbench/ports.rs`: the workbench's ports (the disk,
  watching, sessions, recent files, project settings, levels, frameworks) as one value,
  cloned into every window's workbench.
- `Ports::local()` in `crates/app/app/src/ports.rs` (not under `workbench/`, which may name
  no adapter): the local family, built from the `fs-local` and `storage` adapters in one
  place, so a window never gets the disk of one family and the sessions of another.

## Related patterns

- [Factory Method](factory-method.md): each member of the family can be made by one.
- [Adapter](adapter.md): the members are usually adapters of one infrastructure.
- [Facade](facade.md): a facade often receives its ports as such a family.
- [Singleton](singleton.md): a family is passed down, not reached through a global.
