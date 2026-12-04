# Domain-driven design in this project

How the code is shaped by the domain, and where each piece goes. The sources this guide
follows are `docs/plan/02-arhitectura-ddd.md` (the architecture plan), `architecture.toml`
(the layers and what each may depend on, checked by `cargo xtask check-deps`),
`CLAUDE.md`, `.claude/rules/code.md` and `.claude/rules/modules.md`. When they disagree
with this page, they win.

## 1. What domain-driven design is

**Its aim.** The code is shaped by the domain it serves and speaks that domain's language:
the types, functions and modules are named after what the people who use the program talk
about (a document, a selection, a repository's status, a folder's size), and the rules of
the domain live in one place, free of storage, screens and threads.

### The strategic part

- **Bounded context.** A part of the system with its own model and its own meaning for its
  words. "Change" means one thing to the document (an edit) and another to version control
  (a modified file); each context keeps its own model, and they exchange ids and immutable
  values, never shared entities.
- **Ubiquitous language.** The words of the domain, used the same way in conversations,
  plans and code. A type's name is the domain's term, not its data structure (`wanted`,
  `shown`, `Report`, not `vec`, `map`, `data`).
- **Context map.** How the contexts relate: who depends on whom, what passes between them
  and through what (a shared kernel of basic types, a published contract, an event).

### The tactical part

- **Entity.** An object defined by its identity, which stays the same while its state
  changes (a document is the same document after every edit).
- **Value object.** An object defined only by its value, immutable and freely copied (a
  text position, a measured size); two equal values are interchangeable.
- **Aggregate.** A cluster of entities and values changed only through its root, which
  keeps its rules true (the document guards its buffer, selections and undo history
  together).
- **Domain service.** An operation of the domain that belongs to no single entity: a pure
  function or a small stateless type.
- **Domain event.** A fact that happened in the domain ("a file was saved"), published for
  whoever cares; the publisher doesn't know its listeners.
- **Repository / port.** An interface, in the domain's words, for what the domain needs
  from outside: finding and keeping aggregates (a repository), or any other capability (the
  disk, a program, a clock). The domain owns the interface; the infrastructure implements
  it.
- **Factory.** What builds a complex aggregate or object, when a constructor isn't enough.
- **Application service / use case.** Orchestrates a user's action: takes the request,
  calls the domain and the ports, reports the result. It holds no domain rules of its own.

## 2. How this project applies it

### The four roots

`crates/` holds four things, and `check-deps` refuses a fifth (plan 105):

| Root | What it holds |
|---|---|
| `crates/kernel/` | The foundation: `kernel` (ids, text positions, the event bus, work pools, caches) and the pure `reactive`, `i18n`, `extensions`. The shared kernel every context may use. |
| `crates/platform/` | The shared capabilities, always loaded, grouped by domain (`code`, `vcs`, `workbench`, `ui`…), each with its `domain/` and `infra/`. |
| `crates/modules/` | The features, plug and play, grouped by domain (`project`, `vcs`, `database`…). |
| `crates/app/` | The programs: the editor (the composition root) with the crates only it uses beside it, and the language server. |

The crate tree shown in section 4 of the architecture plan predates plan 105; the current
layout is the one above, and `architecture.toml` lists every layer's paths.

### A module's (or a capability's) anatomy

Every module has the same anatomy (`.claude/rules/modules.md`), and a shared capability the
same, without views of its own:

- `domain/`: its models, pure rules, DTOs and ports (traits for the disk, the network,
  processes). No I/O: the layer's clippy rules forbid the disk, threads, the clock and
  processes; they come in through ports.
- `infra/`: the adapters that implement those ports (file system, version control, HTTP,
  SSH…).
- `src/application/`: the use cases, as reactive models (`reactive::Model`): state in
  `Tracked` fields written only by `apply`, work started as effects whose results come back
  as messages. They do no I/O themselves: they get the ports. `check-deps`
  (`xtask/src/anatomy.rs`) refuses a use case that names `crate::views`, `std::fs` or
  `std::process`.
- `src/views/`: the components, drawing and controls only, built from `ui-components`.
- `locales/` and `tests/` (a model tested with a fake port on `kernel::work::Manual`).

### Bounded contexts are module families

A module with its `domain/` and `infra/` crates is a family, and a family is a bounded
context. Families never know each other: no module depends on another's crate, reads its
files or names its commands, views or windows; removing one changes nothing in the others.
They meet only through four mechanisms, each for one thing:

- **contribution** (`ModuleContext::contribute`, `crates/kernel/extensions/src/lib.rs`):
  "I offer something", known at start;
- **event** (the project's own bus): "it happened", any listeners, no answer;
- **request** (`Answers::of` and `ask`,
  `crates/platform/workbench/model/domain/src/answers.rs`; request types in
  `crates/platform/workbench/contracts/domain/`): "do it / tell me", at most one answers,
  `None` when nobody does;
- **host** (`WorkbenchHost`, `crates/platform/workbench/model/domain/src/host.rs`): what
  only the app can do.

Shared contracts sit in `contracts` or `workbench-model`, by domain, and say only data, so
a module could one day live in another process. `check-deps` refuses coupling
(`xtask/src/module_coupling.rs`) and paths into another module's folder
(`xtask/src/module_files.rs`).

### Ports and adapters

The domain declares what it needs as a trait; the infrastructure implements it; the
composition root plugs one into the other.

- `Repository` in `crates/platform/vcs/version-control/domain/src/lib.rs` is the port for a
  repository's state and operations; `GitRepository` in
  `crates/modules/vcs/git/infra/src/lib.rs` implements it by running the version-control
  program.
- `SizesDisk` in `crates/modules/project/folder-sizes/domain/src/lib.rs` is implemented by
  `LocalDisk` in `crates/modules/project/folder-sizes/infra/src/lib.rs` (traced in
  section 4).

**Repositories are ports** like any other: where something is kept (a project's session,
its recent files, its settings) is a trait in a domain crate, and `Ports` in
`crates/app/app/src/workbench/ports.rs` holds them (`SessionStore`, `RecentFiles`,
`ProjectLevelsStore`…), answered by the `storage` adapters in `Ports::local()`
(`crates/app/app/src/ports.rs`).

### Entities, values and aggregates

- `Document` in `crates/platform/code/document/domain/src/domain/document.rs` is an
  aggregate: its id (`DocumentId`, `crates/kernel/kernel/src/id.rs`), buffer, selections
  and undo history change only through it (`apply`, `undo`, `redo`).
- `TextPosition` (`crates/kernel/kernel/src/text.rs`) and `Transaction`
  (`crates/platform/code/document/domain/src/domain/edit.rs`) are value objects.
- Identities that must never repeat are UUID v4 (`ProjectId`, `crates/kernel/kernel/src/id.rs`).

### Domain events on the project's own bus

Events are types implementing `kernel::DomainEvent`, published on `EventBus`
(`crates/kernel/kernel/src/event.rs`). Each open project has its own bus, made with it and
gone with it, so another project's work never reaches it. For example `FileSaved`
(`crates/platform/code/document/domain/src/events.rs`) is published in
`crates/app/app/src/workbench/saving.rs` and followed in
`crates/app/app/editor-services/src/project_disk.rs`. Listeners follow events with queues
that merge repeated work (`kernel::queue`) instead of being called.

### The app is only the composition root

`crates/app/app` reads the settings, registers the modules listed in `modules.toml`
(`builtin_modules.rs`, written by `cargo xtask modules`), chooses the rendering driver,
builds the adapters and hands them to whoever needs them. It holds no domain rules and
names no module: `check-deps` builds it with no module at all, and refuses an adapter named
in `crates/app/app/src/workbench/` (`xtask/src/app_sources.rs`): adapters arrive through
`Ports`.

## 3. How to add a feature the DDD way

1. **Name it in the domain's words.** Decide which bounded context it belongs to: a new
   module (`crates/modules/<group>/<name>/`, listed in `modules.toml`, then
   `cargo xtask modules`) or an existing one. A capability every module needs goes in
   `crates/platform/<group>/<capability>/`.
2. **Domain first** (`domain/`): the models, the rules as pure functions, the DTOs, and a
   trait for each thing it needs from outside (disk, network, process, clock). No I/O.
   It may use `kernel`, the platform's domains and its group's shared crates only.
3. **Adapters** (`infra/`): implement the ports. They may use their own domain, the
   platform's domains and infrastructure, and the shared tools (`infra-shared`); never a
   view.
4. **Use cases** (`src/application/`): a reactive model that takes the ports, starts the
   work as effects on a named pool, and receives results as messages. No `std::fs`, no
   `std::process`, no `crate::views`.
5. **Views** (`src/views/`): draw the model's state with `ui-components`; nothing heavy on
   the UI thread.
6. **Wire it in the module's crate** (`src/lib.rs`, at most 400 lines): contribute its
   commands, menus, viewer provider, tool window; plug the adapter into the model there
   (or receive it from the app's `Ports` for workbench-wide ports).
7. **Talk to others only through the four mechanisms.** A new contract goes in `contracts`
   or `workbench-model`, data only.
8. **Tests** under `tests/unit/`, mirroring `src/`: the model with a fake port on
   `Manual`, the domain's rules directly.
9. **A new crate gets its layer** in `architecture.toml` (and `module_infra.owned` for an
   adapter a module owns).

What may depend on what (from `architecture.toml`):

| Layer | May use |
|---|---|
| `kernel` | nothing of the workspace |
| `domain` (kernel's pure crates, platform `domain/`) | `kernel`, `domain` |
| `infra` (platform `infra/`) | `kernel`, `domain`, `infra-shared` |
| `module-domain` | `kernel`, `domain`, `module-shared` |
| `module-infra` | `kernel`, `domain`, `infra-shared`, `infra`, `module-domain`, `module-shared` |
| `module` | `kernel`, `domain`, `render-api`, `text`, `ui`, `infra`, `infra-shared`, `module-domain`, `module-infra`, `module-shared` (never another `module`) |
| `app` | everything |

`cargo xtask check-deps` refuses: a crate in no layer or a dependency its layer doesn't
allow; a module that knows another (`module_coupling.rs`) or reaches into its folder
(`module_files.rs`); a use case naming views, the disk or processes (`anatomy.rs`); an
adapter or a module named in the app's workbench (`app_sources.rs`); a process-wide
`static` without its `// process-wide:` comment (`statics.rs`); a function with more than
three arguments besides `self` (`signatures.rs`).

## 4. A worked example: folder sizes

The module that measures how much a folder holds, folder by folder,
`crates/modules/project/folder-sizes/`.

| Layer | Path | What it holds |
|---|---|---|
| Domain | `domain/src/lib.rs` | The values: `Node` (a folder or file, its size and children), `Report` (a measure, when it was taken), `Progress`; the rules: limits (`DEPTH_MOST`, `ENTRIES_MOST`, `FOLDERS_MOST`), `kept` (which children are shown), `report_file` (where a measure is kept); the port: `SizesDisk` (`measure`, `load`, `save`). Its only external crate is `serde`. |
| Infrastructure | `infra/src/lib.rs` | `LocalDisk`, the adapter: `impl SizesDisk for LocalDisk` walks the file system (no links followed, with limits) and reads and writes the kept report. |
| Application | `src/application/sizes.rs` | `Sizes`, the use case as a reactive model: it holds an `Arc<dyn SizesDisk>`, its state in `Tracked` fields (`report`, `failed`, `trail`, `progress`), `apply` on `SizesMessage`, and its reads and measures as effects on the `folder-sizes` pool. Its `Default` uses `Unwired`, a port with no disk. |
| Views | `src/views/sizes.rs`, `src/views/sizes/` | `SizesView`, holding a `reactive::Store<Sizes>`; drawing (`paint.rs`) and capabilities (`capabilities.rs`). |
| Wiring | `src/lib.rs` | The module: contributes the `folder_sizes.analyze` command (`ANALYZE`), its tree menu row, its threads, and a `ViewerProvider` whose `open` makes `SizesView::new(Arc::new(folder_sizes_infra::LocalDisk))`: the adapter is plugged into the port here. |
| Tests | `tests/unit/application/sizes.rs` | The model run on `kernel::work::Manual`, its messages sent directly, no disk touched. |

Following one action: the user picks "Analyze Size" on a folder of the tree; the command's
handler asks the host to open a tab; the app asks the viewer providers and this module's
makes the view with the local disk; the view sends `Open` to its model; the model's effect
calls `SizesDisk::load`, then `measure` on its pool, and the results come back as
messages that write its `Tracked` state; the view redraws from it. The domain never saw the
file system, and the app never named the module.

## 5. Patterns that carry it

- [Adapter](../patterns/adapter.md): infra adapters implementing domain ports.
- [Strategy](../patterns/strategy.md): ports, repositories among them, as interchangeable
  implementations chosen at the composition root.
- [Abstract Factory](../patterns/abstract-factory.md): `Ports::local()`, one family of
  adapters.
- [Facade](../patterns/facade.md): `WorkbenchHost`, the app as modules see it.
- [Mediator](../patterns/mediator.md): contexts meeting only through contribution, event,
  request and host.
- [Observer](../patterns/observer.md): domain events on the project's bus; reactive models.
- [State](../patterns/state.md): a use case's phases.
- [Command](../patterns/command.md): commands and the document's transactions.
- [Factory Method](../patterns/factory-method.md): viewer providers making views.
