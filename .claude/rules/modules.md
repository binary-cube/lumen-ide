# How modules talk

Part of the project's rules: [index](project-conventions.md). Related: [writing code](code.md), [UI components](ui-components.md), [modals](modals.md).

**A module is added or taken out in `modules.toml`** (the root's list, in the order the app
registers them), then `cargo xtask modules` writes the app's side: its optional dependency
(a feature of the app, on by default) and its registration (`builtin_modules.rs`).
`check-deps` refuses that side out of date, and the gate builds the app with no module at all,
so the app can't name one.

**A module is a whole pack** (asked 2026-12-02): everything it needs is in its folder, so it
can be taken out or moved as one, plug and play. Its anatomy is the same for every module (and
for the shared capabilities, plan 105):
- `src/application/` — the use cases: its reactive models, which orchestrate and do no I/O
  (they get the ports);
- `src/views/` — its components: drawing and controls only;
- `domain/` — its DTOs, pure rules and ports (traits for disk, network, processes);
- `infra/` — the adapters implementing those ports (fs, git, http, ssh…);
- `locales/`, `tests/` (a model tested with a fake port on `Manual`).

**The anatomy is the same even where a part is empty** (plan 123r): a module's `domain/` and
`infra/` crates exist from its first day (`cargo xtask new-module` makes them), empty while it
has no pure rule or port. The first pure rule goes in `domain/`, the first disk, network or
process behind a port in `infra/` — never into the module's crate because the empty one was
"not worth it" (`check-deps` counts the module crate's disk questions and drawing outside
`src/views/`, lists that only shrink).

`check-deps` refuses a use case (`src/application/`) that names `crate::views`, `std::fs` or
`std::process` (`xtask/src/anatomy.rs`): what a model and a view share lives beside the model,
the disk and the processes behind a port.

The root is `kernel/` (the foundation), `platform/` (the shared capabilities, the anatomy of a
module but always loaded), `modules/` (the features, plug and play) and `app/` (the programs)
(plan 105).

**A module is a family** (plan 104, variant B), in its group's folder:
- its crate (the module: what it contributes, its views, its `src/application/` models on
  `reactive`);
- `domain/` beside it (its rules, pure: `kernel`, `reactive` and the common domains only)
  and `infra/` (its disk, network, processes: its domain plus the common infrastructure),
  one crate each, or several under them (`infra/<crate>`, the folder named as the package);
- what its group's modules share in `<group>/shared/<crate>`.

A module takes from outside its family only the host's zone (`architecture.toml`'s
`[host_zone]`, each with why it's common); `check-deps` refuses the rest.

Modules don't know each other: no module depends on another's crate, reads its files or
names its commands, views or windows. Removing one changes nothing in the others.
They meet only through:

1. **Contribution** (`ctx.contribute`): "I offer something", known at start (a viewer
   provider, a tool window, a command, a menu, an assist, a service, a reporter).
2. **Event** (the project's own bus: `ProjectContext.events` / `ProjectView.events`):
   "it happened", any listeners, no answer. Each project has its own bus.
3. **Request** (`contracts`, `Answers::of`, `host.ask`; a view: `ViewerAction::Ask`):
   "do it / tell me", at most one answers; `None` means nobody does — handle it.
4. **Host** (`WorkbenchHost`, `ViewerAction::WithHost`, `AppRequest`): what only the app can
   do (windows, tabs, clipboard, pickers, opening a browser, the system's web engine).

**A module's data reaches the others only through what it contributes** (plan 105h, asked
2026-12-02): nothing outside a module's family — the platform, the kernel, the app, another
module; sources or tests — names a path into its folder or walks the modules' folder
(`check-deps`: `xtask/src/module_files.rs`; only `xtask` reads the tree). So:
- **a kind of contribution that carries data with rules of its own** (a server's description)
  has its parser and its check in its contract's crate (`extensions::Checked`, declared with
  `extensions::checked!` beside the type): the app's one test checks every loaded
  contribution of every checked kind, naming none;
- **a module tests its own data** with the contract's parser, from the constant it
  contributes (`SERVERS`), so the test goes with the module;
- **where modules meet** (one's grammar injected in another's, the real servers described by
  many) the test is the app's, the data asked of the load (`Loaded::all`, the app's
  `described`), never read from a module's folder;
- **a shared crate's tests bring data written for themselves.**

What needs a partner is offered only while there is one (`workbench_model::presence`).
Per-project state is `PerProject<T>`. A view gets its project through `set_data`
(`ProjectView`); a panel's work after a picked file comes back through the host.
Modules build their UI from `ui-components` (never `ui-workbench`).

- **Shared contracts sit in the core, ready for modules that live apart** (asked
  2026-11-24): what a module offers or asks of others is an interface (a trait, a request
  and its DTOs) in `contracts`, `workbench-model` or the domain's crate, never a type of a
  module's own. The project's modules may one day leave the app's process or repository:
  a contract says only data (owned, `Send`, serializable when it can be), and nothing of
  the app's internals or another module's.

Made concrete while building the agents (plan 79):

- **Registries the app fills.** A neutral domain crate holds a contract and its registry
  (`agents::AgentProvider`, `mcp::McpTool`); modules contribute, the app registers what
  was contributed at startup. A consumer lists the registry and never names a provider
  (the MCP server names no tool's module; the sessions panel names no agent).
- **A tool window that needs something** says so with `ToolWindowProvider::available`
  (e.g. only while some agent is installed): read from memory, never the disk.
- **Requests between modules are small, named contracts** in `contracts` (`RunInTerminal`,
  `RenameTerminal`, `TerminalRunning`, `RenameSession`, `OpenAgentChat`): the asker handles
  `None` / `false` (nobody answers, the tab is gone: let it go).
- **Identity by key, never by title**: a tab another module opened is found by its key
  (`contracts::terminal::tab_key`) or a UUID, never by its name or a name read from a file.
- **A reply that may come later** is a value that answers once and says "refused" if
  dropped (`mcp::Reply`); whoever waits may give up, and then nothing runs late.
- **An agent is a folder of `modules/ai/agents/`** on `agents::AgentProvider`; what agents
  read alike on disk (finding the program, bounded listings and reads, values kept by
  stamp) is `agent-files`, never copied into each; its own formats stay in its module and
  are checked read-only on a real install before they're written. What the panel keeps of
  a session (favorites, marks, folders) is keyed by agent + id, so a new agent needs
  nothing there.
- **The load names no kind of contribution it doesn't use itself** (plan 102f, asked
  2026-11-30): `app/src/modules.rs` takes the kinds the app uses (languages, grammars, tool
  windows, commands, menus, what goes in `LanguageSupport`); everything else is the load's
  whole (`extensions::Loaded`, from what's left), listed by type by whoever reads it. Panels
  and views get it through `set_data` (`LoadedData`), modules through `Module::joined`. A
  kind's rules (one per id, an order, a filter) are its readers', in its contract's crate;
  what a kind does at start (an agent looking for itself) is its own module's. A new kind of
  contribution never touches `app` (a test fails on a module contract named there).
- **A kind of contribution that shows something says so beside its type**
  (`extensions::shows!(Kind)`: a button, a row, a key, a sign): a hidden module's are let go
  by `Contributions::drop_shown`, the app keeping no list of them.
- **What a module keeps for the whole process stops with it** (plan 102f): a server, a thread
  following every window, an entry in a process table (`paths::register_by`,
  `code_style::register_by`) has its `Module::deactivate` (stop it, `forget(module)`): it may
  be loaded again in the same process. Turning modules on or off applies with "Apply now"
  (Settings → Modules, `AppRequest::ReloadModules`) or at the next start: the windows close
  as Quit closes them, the load stops (`ModuleManager::stop`), a new one is made on a worker
  (`crate::reload`) and each window is made again from it, reopening its project — never a
  window patched part by part.
- **No new process-wide state** (plan 102e): a `static` holding a lock, a lazy value or an
  atomic is shared by every project, window and test. A project's goes in `PerProject` /
  `ProjectData`, a module's in the module; one that truly is the process's (a log, a GPU, an
  id counter) says so in a comment right above it (`// process-wide: why`); `check-deps`
  refuses one without it (`xtask/data/statics.txt`, the list of those from before, is empty
  now). In a long file the statics sit in a child module `process_wide.rs`.
- **Static tables per project**: an entry kept for a project (its wake, its notifier, its
  favorites) is removed when it closes (`kernel::Subscription::on_end` returned from
  `ProjectService::attach`); never "the last window's" handle kept for all.
