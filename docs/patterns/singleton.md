# Singleton

## Intent

Guarantee that a type has one instance and give a global point of access to it.

## The problem it solves

Some resources really are one per process: the log, the GPU, an id counter, the list of
programs the process started. A single instance avoids two of them disagreeing.

## When not to use it

Almost always. A global hides a dependency (a function reads it without saying so), is
shared by every project, window and test running in the same process, and makes tests
order-dependent. Pass the value down instead: a field, a constructor argument, a port.
State per project belongs to the project; state of a module belongs to the module.

## In Rust

A `static` with `OnceLock` / `LazyLock` (or a `Mutex` inside) for what is truly
process-wide; otherwise an `Arc<T>` created once at the composition root and passed to
whoever needs it.

```rust
use std::sync::{Arc, OnceLock};

pub struct Registry { /* … */ }

// process-wide: one registry of the programs this process started.
static REGISTRY: OnceLock<Arc<Registry>> = OnceLock::new();

pub fn registry() -> Option<&'static Arc<Registry>> {
    REGISTRY.get()
}

// Preferred: no global at all.
pub struct Service {
    registry: Arc<Registry>,
}

impl Service {
    pub fn new(registry: Arc<Registry>) -> Self {
        Self { registry }
    }
}
```

## In this project

Avoided. The rule (`.claude/rules/modules.md`, "No new process-wide state") allows a
`static` holding a lock, a lazy value or an atomic only when it is truly the process's, with
a `// process-wide: why` comment right above it; `cargo xtask check-deps` refuses one
without it. Per-project state goes in `PerProject`
(`crates/platform/workbench/model/domain/src/per_project.rs`) or the project's data;
the workbench's adapters arrive as `Ports` (`crates/app/app/src/workbench/ports.rs`).

The few that remain say why, for example `REGISTRY`, `FOUND` and `KEPT` in
`crates/app/app/left-behind/src/lib.rs`: the programs this process started and what an
earlier run left, one list for the whole app.

## Related patterns

- [Abstract Factory](abstract-factory.md): a family of adapters passed down instead.
- [Facade](facade.md): the host modules are given replaces global services.
- [Flyweight](flyweight.md): a shared cache, owned by whoever draws, not global.
