# Design patterns: the known shapes, used when they fit

Part of the project's rules: [index](project-conventions.md). Related: [writing code](code.md),
[modules](modules.md), [UI components](ui-components.md).

**When a problem has a known shape, use the known pattern** (asked 2026-12-03, a rule from now
on): before writing a mechanism, check whether one of the classic patterns below fits; if one
does, build it that way and name it in the doc comment (`/// A strategy: …`), so the next reader
recognizes it. A pattern is a tool, never a goal: no layer of indirection a case doesn't need
(one implementation, no second in sight: a plain function). Rust's own forms come first (a
trait, an enum, a closure, a `fn` table) — the pattern is the shape, not the class diagram.

**Each pattern has its own page** — intent, the problem it solves, when not to use it, how
it's written in Rust, where this project uses it (verified paths), related patterns — indexed
in [`docs/patterns/README.md`](../../docs/patterns/README.md); read it before using one. How
the layers, bounded contexts and ports fit together: [`docs/ddd/README.md`](../../docs/ddd/README.md).

In short, each pattern and where the project uses it (the example to follow):

## Creational

| Pattern | Intent | Here |
|---|---|---|
| Factory Method | a creator says which object to make; its users don't name the type | `ViewerProvider::open` (a module makes its view for a path) |
| Abstract Factory | a family of related objects made together, without naming their types | `Ports::local()` (`app/src/ports.rs`: the disk, the clock… of one environment) |
| Builder | a complex object built step by step, the same steps giving several shapes; a fluent interface (each step gives the value back) | `ButtonSpec`, `process::Run::new(…).dir(…).env(…)`, `Work::on(pool).priority(…)`; `kernel::Text::of(s).one_line().limit(100)` (every change a string needs: one place, chained) |
| Prototype | a new object copied from an existing one, not built from its type | a document's snapshot for undo; rarely needed otherwise |
| Singleton | one instance, reached from everywhere | **avoided**: process-wide state only where it truly is the process's, said in a comment (`// process-wide: why`, [modules](modules.md)); the ones there are counted per file and can't grow (plan 123a, `xtask/data/ratchets/process-wide-statics.txt`): a new one is refused even with its comment |

## Structural

| Pattern | Intent | Here |
|---|---|---|
| Adapter | one interface made to fit another | the `infra/` crates implementing a domain's ports (`GitRepository` for `Repository`) |
| Bridge | an abstraction and its implementation apart, each growing on its own | the renderer's API and its backends (`render-api` / `render-wgpu`) |
| Composite | parts and wholes treated alike, as a tree | `Controls` over a view's parts; the split tree of editor groups |
| Decorator | behavior added around an object, keeping its interface | `workbench_model::Requiring` around a `CommandHandler` |
| Facade | one simple interface over a subsystem | `WorkbenchHost` (what a module may ask of the app) |
| Flyweight | many fine objects sharing their common state | `GlyphAtlas` (render-wgpu), shaped lines shared in `LineCache`, icons by `IconId` |
| Proxy | a stand-in controlling access to the real object | tool windows made on first show (`ToolWindowProvider`); a sleeping view's slot (`SleepPart`); a disk question answered on a worker and kept by key (`ui_components::asked::Asked`) |

## Behavioral

| Pattern | Intent | Here |
|---|---|---|
| Chain of Responsibility | a request passed along handlers until one takes it | the overlays' stack (`Overlay::ALL`), the focused field, then the view, then the editor taking an edit command |
| Command | a request as an object: queued, undone, logged | `CommandId` + `CommandHandler`; `Transaction` for undo |
| Iterator | a collection walked without showing its insides | lazy `Tokens`, the rope's chunks |
| Mediator | parts talking through one mediator instead of to each other | modules meeting only through the app's contracts ([modules](modules.md)) |
| Memento | a state saved and restored without breaking encapsulation | `InTab::memento`, a view's saved state; a field's undo history |
| Observer | dependents told of a change | the project's event bus; reactive `Tracked` / `Derived` |
| State | behavior changing with an internal state, each state its own type | a model's phases (`Phase::Quiet / Reading`), as an enum matched |
| Strategy | interchangeable algorithms behind one interface | `kernel::transforms::TextTransform` (case changes, run by the editor and every field); `SizesDisk` |
| Template Method | an algorithm's skeleton, its steps overridden | traits with default methods (`Viewer`, `Control`: implement what you use; `ui_kit::EditableText`: a field gives its few basic operations, the edit commands and transforms come once) |
| Visitor | an operation over a structure, without changing its types not in its classic form: trees are walked by functions matching the node's kind (a language's extractor); use it when operations multiply over stable node types |

## How to apply

- **A list that grows by cases is a registry or a strategy table, never a chain of `if`s**:
  new text processings are entries of `kernel::transforms::ALL`, new kinds of contribution are
  types the load lists ([modules](modules.md)).
- **Whatever moves goes through `kernel::anim`** (a `Motion` described fluently, its time and
  curve from `anim::look`), and **a test waits through `kernel::eventually::Wait`**
  (`Wait::up_to(…).saying(|| …).surely(…)`, `found`, `holds`, `steady`, `frames`): one place
  each, a step they lack added there.
- **A string is changed through `kernel::Text`** (on one line, without controls or invisible
  characters, limited, a slug, a case…): a step it lacks is added there, never a helper of a
  module's own.
- **One way in, many handlers** (an edit command reaching whatever has the keys) is a chain of
  responsibility walked in one place, never copied per caller.
- **Shared behavior goes in the component, not around it** (a template method or a default
  trait method): every field (one line, several, a module's) gets the edit commands and the
  text transforms from `ui_kit::EditableText`; the app routes them to the field with the keys in
  one place (`Workbench::field_command`).
- A review names a hand-made mechanism that one of these would replace, as it names a copied
  helper.
