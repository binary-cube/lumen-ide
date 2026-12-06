# Adapter

## Intent

Make an existing interface usable where a different one is expected, by wrapping it in a
type that translates one into the other. Neither side changes.

## The problem it solves

The domain states what it needs as a port (a trait in its own words: "measure this
folder", "the repository's status"). The real thing (the disk, a program, a library) speaks
another language. An adapter implements the port over the real thing, so the domain never
sees it and a test can give a fake instead.

## When not to use it

When there is only one implementation and no test needs another, a trait plus an adapter
is ceremony: call the library directly in the layer allowed to. An adapter that leaks the
library's types through the port has not adapted anything.

## In Rust

A trait owned by the consumer (the domain), implemented for a struct in another crate (the
infrastructure) that holds or calls the foreign API. The consumer holds `Arc<dyn Port>` or
is generic over `P: Port`.

```rust
use std::path::Path;

/// The port, in the domain's words.
pub trait Sizes: Send + Sync {
    fn size_of(&self, path: &Path) -> Option<u64>;
}

/// The adapter, in the infrastructure crate: the real disk behind the port.
pub struct LocalSizes;

impl Sizes for LocalSizes {
    fn size_of(&self, path: &Path) -> Option<u64> {
        std::fs::metadata(path).ok().map(|m| m.len())
    }
}

/// A fake for tests: the same port, no disk.
pub struct FixedSizes(pub u64);

impl Sizes for FixedSizes {
    fn size_of(&self, _path: &Path) -> Option<u64> {
        Some(self.0)
    }
}
```

## In this project

The project's ports and adapters rest on it: each `domain/` declares traits, each `infra/`
implements them.

- `GitRepository` in `crates/modules/vcs/git/infra/src/lib.rs` implements
  `version_control::Repository` (`crates/platform/vcs/version-control/domain/src/lib.rs`)
  by running the version-control program and reading its output.
- `LocalDisk` in `crates/modules/project/folder-sizes/infra/src/lib.rs` implements
  `SizesDisk` (`crates/modules/project/folder-sizes/domain/src/lib.rs`) over the file system.
- `Ports::local()` in `crates/app/app/src/ports.rs` plugs the `fs-local` and `storage`
  adapters into the workbench's ports.
- `ListSource` / `TreeSource` in `crates/platform/ui/components/ui-components/src/list_view/source.rs` and
  `crates/platform/ui/components/ui-components/src/tree_view.rs`: the shared list reads each owner's rows where they are (a changed
  file, a branch, a connection, a diagram), nothing copied; each owner writes the small
  adapter (`FileRows`, `BranchNodes`, `Entries`…).

## Related patterns

- [Bridge](bridge.md): designed up front to vary both sides; an adapter fits an existing one.
- [Facade](facade.md): simplifies an interface instead of translating it.
- [Proxy](proxy.md) and [Decorator](decorator.md): keep the same interface; an adapter changes it.
- [Strategy](strategy.md): a port with several adapters is also a choice of strategy.
