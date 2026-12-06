# Strategy

## Intent

Define a family of interchangeable algorithms behind one interface, and let the caller pick
one at run time without changing the code that uses it.

## The problem it solves

The same place must do one of several things: change a text to upper, lower or toggled
case; read sizes from the real disk or from a fake in a test. A `match` in the user of the
algorithm would grow with each new one; a strategy is chosen and passed in.

## When not to use it

With two fixed variants that never grow, an `enum` and a `match` are clearer. A trait for a
single implementation that no test replaces is overhead.

## In Rust

Often lighter than a trait: a `fn` pointer or a closure, or a `const` table of structs
holding one. A trait (`Arc<dyn Trait>` or a generic `S: Trait`) when the strategy has
several methods or state.

```rust
/// A way of ordering rows, picked by its id.
#[derive(Debug, Clone, Copy)]
pub struct Order {
    pub id: &'static str,
    pub compare: fn(&Row, &Row) -> std::cmp::Ordering,
}

#[derive(Debug)]
pub struct Row { pub name: String, pub size: u64 }

pub const BY_NAME: Order = Order { id: "name", compare: |a, b| a.name.cmp(&b.name) };
pub const BY_SIZE: Order = Order { id: "size", compare: |a, b| b.size.cmp(&a.size) };

/// Every order: a new one is one more entry.
pub const ALL: &[Order] = &[BY_NAME, BY_SIZE];

pub fn sorted(mut rows: Vec<Row>, id: &str) -> Vec<Row> {
    if let Some(order) = ALL.iter().find(|o| o.id == id) {
        rows.sort_by(order.compare);
    }
    rows
}
```

## In this project

- `TextTransform` in `crates/kernel/kernel/src/transforms.rs`: each transform is a
  `const` with an `id` and an `apply: fn(&[&str]) -> Vec<String>`; `ALL` lists them and
  `named` picks one. The editor and every field run whichever is asked, and a new one is
  one more entry.
- `SizesDisk` in `crates/modules/project/folder-sizes/domain/src/lib.rs`: the model in
  `crates/modules/project/folder-sizes/src/application/sizes.rs` takes an
  `Arc<dyn SizesDisk>`, given `LocalDisk` in the app and a fake in tests. Ports in general
  are strategies chosen at the composition root, which is also how repositories are
  handled here: a repository is a port (`SessionStore`, `RecentFiles` in
  `crates/app/app/src/workbench/ports.rs`) with an adapter.
- `RendererFactory` in `crates/platform/ui/render/render-api/src/renderer.rs`: the
  rendering driver is chosen once, from the factories that succeed.
- `Shape` in `crates/platform/ui/components/ui-components/src/list_view/source.rs`: which rows are shown and in what order — every
  row (`Flat`) or the open folders' (a tree's) — so the list's keys, paint and mouse walk
  either alike.

## Related patterns

- [State](state.md): same shape, but the state switches itself.
- [Template Method](template-method.md): varies steps by overriding; a strategy by passing.
- [Bridge](bridge.md): the implementation side is a strategy chosen once.
- [Adapter](adapter.md): a port's adapters are its strategies.
- [Command](command.md): a handler is a strategy for one action.
