# Factory Method

## Intent

Let a subtype decide which concrete object to make, while the caller only knows the
interface of what it gets back. The caller asks "make me one" and never names the concrete
type.

## The problem it solves

A part of the program has to create objects whose concrete type it can't know: they come
from code written later, or from code it must not depend on. A list of providers, each able
to make its own kind of thing behind one shared interface, removes the `match` over every
kind from the caller.

## When not to use it

When there is one concrete type, or a closed set known in one crate, a plain constructor or
an `enum` is shorter and easier to follow. A factory trait adds a level of indirection, a
`Box<dyn …>` and a heap allocation per object; pay for it only where the set of kinds is
open.

## In Rust

A trait with a method that returns a boxed trait object (or an associated type, when the
caller is generic). The registry holds `Box<dyn Provider>` or `Arc<dyn Provider>` and asks
each one in turn.

```rust
pub trait Report {
    fn render(&self) -> String;
}

pub trait ReportProvider: Send + Sync {
    /// Whether this provider makes reports for `kind`.
    fn handles(&self, kind: &str) -> bool;
    /// The report itself: the caller never names its type.
    fn make(&self, kind: &str) -> Box<dyn Report>;
}

struct Csv;
impl Report for Csv {
    fn render(&self) -> String { "a,b\n".into() }
}

struct CsvProvider;
impl ReportProvider for CsvProvider {
    fn handles(&self, kind: &str) -> bool { kind == "csv" }
    fn make(&self, _kind: &str) -> Box<dyn Report> { Box::new(Csv) }
}

fn report(providers: &[Box<dyn ReportProvider>], kind: &str) -> Option<Box<dyn Report>> {
    providers.iter().find(|p| p.handles(kind)).map(|p| p.make(kind))
}
```

## In this project

- `ViewerProvider::open` in
  `crates/platform/ui/components/ui-components/src/viewer/mod.rs`: each module contributes
  a provider that says which files it shows (`kind`) and makes its own `Box<dyn Viewer>`;
  the app asks the providers and never names a view.
- `Provider` in `crates/modules/project/folder-sizes/src/lib.rs`: one such provider, whose
  `open` makes a `SizesView` wired to its disk adapter.
- `RendererFactory::create` in `crates/platform/ui/render/render-api/src/renderer.rs`
  (implemented by `WgpuRendererFactory` in `crates/platform/ui/render/render-wgpu/src/lib.rs`):
  the app tries the factories in order and gets a `Box<dyn Renderer>`.
- `TreePreset::made` in `crates/platform/ui/components/ui-components/src/tree_view/preset.rs`: a view whose tree has a look of its
  own (its rows' height, its indentation, a filter field) names a preset; its field is a
  `Preset<K, P>`, made by `P` as `Default` and read as the tree it is.

## Related patterns

- [Abstract Factory](abstract-factory.md): a family of factory methods kept together.
- [Template Method](template-method.md): a factory method is often one step of a template.
- [Prototype](prototype.md): making a new object by copying one instead of constructing it.
