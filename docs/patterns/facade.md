# Facade

## Intent

Give one simple interface to a set of subsystems, so that clients use the interface and
never reach the parts behind it.

## The problem it solves

A module needs the open project, the active file, a tab opened, a background job started,
a notification shown. Reaching the windows, tabs, workers and notifier directly would tie
every module to the app's internals; one interface lets them change freely.

## When not to use it

A facade that grows a method for every need becomes a second copy of everything behind it.
Split it by capability, and let clients that need a subsystem's full power use that
subsystem's own interface.

## In Rust

A trait the clients receive as `&mut dyn Host` (or generic `H: Host`), implemented by the
application over its real parts, and by a small fake in tests. Capabilities can be
supertraits with default methods that say "not here", so a fake implements only what it
uses.

```rust
use std::path::PathBuf;

pub trait Notify {
    fn notify(&mut self, _text: &str) {}
}

/// What a plug-in sees of the application.
pub trait Host: Notify {
    fn project_root(&self) -> Option<PathBuf>;
    fn open(&mut self, path: PathBuf);
}

pub fn open_readme(host: &mut dyn Host) {
    match host.project_root() {
        Some(root) => host.open(root.join("README")),
        None => host.notify("no project"),
    }
}
```

## In this project

- `WorkbenchHost` in `crates/platform/workbench/model/domain/src/host.rs`: the workbench
  as modules see it (the project, the active file, asking, background work, telling the
  user), built from capability traits (`ViewHost`, `EditorHost`, `RefactoringHost`,
  `ServicesHost`, `SystemHost`) whose methods default to "not here". Every command handler
  gets it; no module names the app's types.

## Related patterns

- [Mediator](mediator.md): the facade is also how modules reach the app that mediates them.
- [Adapter](adapter.md): translates an interface; a facade simplifies many.
- [Abstract Factory](abstract-factory.md): can supply the parts behind a facade.
- [Singleton](singleton.md): the facade is passed in, never global.
