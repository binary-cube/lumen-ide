# Design patterns

The classic catalog of 22 design patterns, each described for Rust and with where (or
whether) this project uses it. Every example names a real type and its file; where a pattern
is avoided, its page says why and what is done instead.

## Creational

| Pattern | Intent | Where we use it here |
|---|---|---|
| [Factory Method](factory-method.md) | Let an implementation decide which concrete object to make behind a shared interface. | `ViewerProvider::open`: each module makes its own `Box<dyn Viewer>`; `RendererFactory::create`. |
| [Abstract Factory](abstract-factory.md) | One object that makes a whole family of related objects. | `Ports::local()`: the workbench's local adapters as one set. |
| [Builder](builder.md) | Put a value with many optional parts together step by step from defaults. | `ButtonSpec`, `process::Run`, `kernel::work::Work::on(…).priority(…)`. |
| [Prototype](prototype.md) | Make new objects by copying an existing one. | Rarely needed (`Clone` covers it); `TextBuffer::snapshot`, an O(1) copy of the rope. |
| [Singleton](singleton.md) | One instance of a type, reachable globally. | Avoided: values passed down; the few process-wide statics say why (`// process-wide:`). |

## Structural

| Pattern | Intent | Where we use it here |
|---|---|---|
| [Adapter](adapter.md) | Make an existing interface fit the one expected. | Infra adapters for domain ports: `GitRepository` → `Repository`, `LocalDisk` → `SizesDisk`. |
| [Bridge](bridge.md) | Split an abstraction from its implementation so both can vary. | `render-api` (scene, `Renderer`) vs `render-wgpu` and `render-software`. |
| [Composite](composite.md) | Treat single objects and groups of them through one interface. | `SplitTree` of editor groups; a view's parts as `Controls`, embedded views too. |
| [Decorator](decorator.md) | Add behavior by wrapping an object behind the same interface. | `Requiring` around a `CommandHandler`; `WithIcons` around a glyph rasterizer. |
| [Facade](facade.md) | One simple interface over many subsystems. | `WorkbenchHost`: the app as modules see it. |
| [Flyweight](flyweight.md) | Share what many small objects have in common. | `GlyphAtlas`, the shaped lines' cache, `IconId`. |
| [Proxy](proxy.md) | A stand-in controlling access to another object. | Tool windows made on first show; sleeping views (`SleepPart`); `Deferred`. |

## Behavioral

| Pattern | Intent | Where we use it here |
|---|---|---|
| [Chain of Responsibility](chain-of-responsibility.md) | Pass a request along handlers until one takes it. | `Overlay::ALL` and `OverlaySlot`; edit commands: overlay, field, view, editor. |
| [Command](command.md) | A request as a value: named, bound, queued, undone. | `CommandId` + `CommandHandler`; the document's `Transaction` and its inverse. |
| [Iterator](iterator.md) | Go through elements one at a time without exposing the structure. | `Tokens` in `code_tokens.rs`; the rope's `chunks`. |
| [Mediator](mediator.md) | Objects talk through one central object, not to each other. | Modules meet only through contribution, event, request and host. |
| [Memento](memento.md) | Save state as a value to restore it later. | A field's undo `History`; `InTab::memento`; a refactoring's `Undo`. |
| [Observer](observer.md) | Subscribers told when something happens. | The project's `EventBus`; reactive `Tracked` / `Derived` stamps. |
| [State](state.md) | Behavior that follows an explicit state value. | Models' `Phase` enums (git changes, git writes, updates). |
| [Strategy](strategy.md) | Interchangeable algorithms behind one interface, picked at run time. | `kernel::transforms::TextTransform`; ports such as `SizesDisk`. |
| [Template Method](template-method.md) | An algorithm's outline written once, its steps supplied by each implementation. | Traits with default methods: `EditableText`, `Viewer`, `Control`, `OverlaySlot`. |
| [Visitor](visitor.md) | Operations kept apart from the structure they walk. | Avoided in its classic form: recursive functions with `match` over the node's kind. |

See also: [domain-driven design in this project](../ddd/README.md).
