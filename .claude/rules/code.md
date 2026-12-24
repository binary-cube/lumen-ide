# Writing code

Part of the project's rules: [index](project-conventions.md). Related: [modules](modules.md), [UI components](ui-components.md), [the log](logging.md), [performance](performance.md).

- **English everywhere in code**: comments, docs, logs, errors, `Cargo.toml` descriptions.
  User-facing text lives in the locales (both, always): the app's in
  `crates/kernel/i18n/locales/{ro,en}.toml`, a module's in its own `locales/{ro,en}.toml`
  (`i18n::module_texts!();` in its `lib.rs`; `check-deps` checks each key is in one catalog);
  plans in `docs/plan/` stay Romanian. Replies to the user are Romanian.
- **Doc comments say what a thing is or does, in short prose**, often with a colon:
  `/// The file's environments: the public one, the private one, the local one.` A module
  starts with `//!` describing what it is for and how it behaves (what runs where, what is
  kept, what is let go). Comments explain *why*, not *what the next line does*.
- **Names are descriptive technical terms** (`indexer`, `http-environments`), never the
  app's name (`lumen`); thread names too (`http-run`, `http-view`). A saved id that changes
  keeps an alias.
- **Small, focused files**; a big feature is a folder (`editor/{mod,form,paint,…}.rs`). A file
  under `src/` has at most 800 lines; the longer ones from before are listed with their length
  in `xtask/data/long-files.txt` and only shrink (`check-deps`: never one new, never one grown;
  split, it leaves the list).
  One place for each thing: no duplicated helpers (share them in the crate:
  `format::method_color`, `page::open_in_browser`).
- **A view is split by what its parts do, each in a file of its own** (asked 2026-12-01): the
  view's folder holds its state and its `impl Viewer` (`mod.rs` / `view.rs`), its drawing
  (`paint.rs` or `paint/`), its input when it's long (`input.rs`, `pointer.rs`, `keys.rs`), and
  its capabilities — `impl InTab`, `ModalView`, `FileView`, `Upkeep`, `Placed`, `Zoomable`,
  `Selecting`, `Pointing`, `TextEditing`… — in a child `capabilities.rs` (`use super::*;`: a
  child sees its parent's private fields, nothing is widened). A module's `lib.rs` only wires
  it (at most 400 lines, `check-deps`); what it does lives in files named after it (`view.rs`,
  `model.rs`, `handlers.rs`, `support.rs`).
- **Tests in separate files** under `tests/unit/`, mirroring `src/`, included with
  `#[cfg(test)] #[path = "…"] mod tests;`. **The app's tests name no module** (plan 109, asked
  2026-12-03): they take what they need by what it declares (commands by `Requires` / `When`,
  windows by `ToolContent`, themes as loaded). A module's own behavior through the app is an
  integration test, under `crates/app/app/tests/integration/` (mirroring `tests/unit/`: a
  whole file moved there, or a unit file's `mod integration` beside it). A module is named
  only there, in the snapshots (`src/snapshot/`) and in the loading (`src/modules.rs`, the
  generated `src/builtin_modules.rs`); `check-deps` refuses a module's crate named in code
  anywhere else. It doesn't read texts: a module's id or its data in quotes (`"lang.php"`, a
  theme's id) is the author's to keep out, the same way. Every new behavior gets a test; fixes get a
  test that failed before. **A test leaves nothing behind** (asked 2026-12-03): its files go
  in a `kernel::Scratch` (a fresh folder, removed when let go, also when the test fails; kept
  bound to a name, never `_`; an app test's window holds it with `Workbench::keep`), a folder
  shared by a test process is `kernel::scratch::for_process`; the gate lists what each test
  binary left (`target/checks/leftovers.txt`). A project's data (`.lumen/…`) is written only
  while the project is there (`kernel::paths::make_project_dir`, `files::write_atomic_into`):
  a late write never makes a deleted project again. **A test waits through
  `kernel::eventually`** (`until`, `surely`, `found`, or the fluent `Wait`: a shared deadline
  `Wait::till`, a message written when the time is up `.saying(|| …)`, a quiet moment
  `.holds`, work settling `.steady`, frames let run `.frames`), never a loop of its own; a
  test double that blocks waits at a `kernel::sync::Gate`. Every wait has an end and says what
  it waited for. A pause of the app's let pass is a `sleep` until plan 110's test clock. A test against the network uses a server of its own on the loopback.
- **`crates/` holds four things** (plan 105; `check-deps` refuses a fifth): `kernel/` (the
  foundation: `kernel`, and the pure `reactive`, `i18n`, `extensions`), `platform/` (the
  shared capabilities, always loaded), `modules/` (the features, plug and play) and `app/`
  (the programs: the editor with the crates only it uses beside it, the language server).
- **A shared capability has a module's anatomy**: `crates/platform/<group>/<capability>/`
  with its `domain/` (pure: models, parsing, rules, ports; no I/O) and its `infra/` (the
  adapters implementing the ports), each one crate or several under it
  (`infra/<package>`). A new crate gets its layer (and, for an infra crate a module owns,
  `module_infra.owned`) in `architecture.toml`; `cargo xtask check-deps` checks. External
  crates allowed in the domain are listed there with the reason. Each `domain/` and `infra/`
  holds its layer's clippy rules, written by `cargo xtask modules` from `clippy-domain.toml`
  and `clippy-infra.toml` (never edited by hand).
- **Crates are grouped by domain**, with the modules' group names (`ai`, `appearance`,
  `code`, `database`, `diagrams`, `editing`, `http`, `project`, `system`, `terminal`, `vcs`,
  `viewers`, `web`; families of one kind: `languages`, `frameworks`; on the platform also
  `workbench` for the contracts between the app and the modules, `files`, `media`, and `ui`
  for the window's stack): a new crate goes in its group's folder
  (`crates/platform/http/environments/domain`, `crates/platform/http/environments/infra`).
  A group is a domain the user knows, never "other" (`tools`); one past ten modules is
  split, unless it's a family.
- **The architecture is component-based and reactive** (as a front-end framework's components
  and stores; asked 2026-12-01, a project rule): every view is a component, and its state
  is a model it holds, never loose fields beside its drawing.
  - **The model** (`reactive`): its state in `Tracked` fields written only by `Model::apply`
    (no I/O there); the work in `effects` (`start`, `start_after`); the results come back as
    messages. It's a `Store` for one view, or a `Shared` for a project's service and its
    views, and it's tested without a window on `kernel::work::Manual`.
  - **What it holds:** what's read or awaited (disk, network, processes, workers), and what
    the domain says (filters, pages, the selection that means something). What follows from
    it is a `Derived`.
  - **The component (the view)** holds only what drawing needs: rects, hover, scroll, its
    parts' `Controls`.
  - **A `Pending`** is a single result inside a model or a small part, never a reason for a
    view without a model.
  - **No wait without an end:** a job the model waits on (a read, a write, a phase the view
    shows) starts with what it tells if the job falls (`start_or`, `start_kept_or`: an empty
    result, the failure said), so no view stays "loading" and no dialog stays locked. A
    read starts once while it runs, not again at each message.
  - **A store never crosses modules**: `contracts` and `workbench-model` never depend on
    `reactive`.
  - A view found with its state as loose fields is moved onto its model, like any other bug
    of the architecture.
  - **A view needs no model when it waits for nothing** (plan 123, D7): it draws what it's
    given or what's in memory (a color's swatches, a list of shells, a preview's page), its
    state the drawing's own. Two kinds of work look like waiting but aren't the view's
    state, so they ask for no model either:
    - work that isn't the view's: a process's service (keeping awake, the update checks), a
      command's background job (`host.spawn`), a settings block's action (a `Pending` in
      the block);
    - a live stream the view drives at every frame and key (a terminal's PTY session, a
      log's reader behind its grid source, said `// a stream:`), its start one `Pending`.
    The day such a view waits for a read, a worker or an answer of its own, it gets its
    model: the exception is what it does now, not what it is.
- **Settings** only through `Setting<T>` and the settings service; **caches** from
  `kernel::cache`; **ids** that never repeat are UUID v4.
- **A port fails with a `kernel::Failure`** (`kind` + `detail`, plan 123g), never a
  `String`: the module says the kind in the user's words (its locales), the detail stays for
  the log; `check-deps` counts `Result<_, String>` in `domain/` (a list that only shrinks).
- **Untrusted input is handled as hostile**: no unchecked arithmetic on server/user values
  (`saturating_*`, `checked_*`), no byte-index slicing that could split a char, no newline
  injection when writing a file from imported data, limits on walks (depth, count, no
  symlinks), secrets hidden wherever shown, never logged.

## How it reads

- **Plain, short prose in comments**, as the code around it: what a thing is, then why it
  behaves so (`/// The rows asked again: the grid asks only when its range changes.`).
  No comment that repeats the next line; no history ("was", "now", "fixed") — that goes in
  the commit.
- **Names say what a thing is in the domain** (`wanted`, `shown`, `latest`), not its type
  (`vec`, `map`, `data`); a `bool` reads as a state (`paused`, `open`); a function as what
  it gives or does (`listed()`, `ask_wanted()`).
- **Constants, never magic numbers**: a size, a delay, a limit is a named `const` with a
  doc comment saying its unit and why that value (`/// The bytes read at a time.`).
- **Data goes in DTOs, never long lists of arguments** (asked 2026-11-24): what a
  function, a constructor or a contract takes is a named struct of its own (its fields
  documented, `Default` where a field has an obvious one, new fields added without
  touching the callers), or a few small tuples of what belongs together
  (`(doc, folds)`). Never `#[allow(clippy::too_many_arguments)]` (none is left): clippy refuses
  the long list, `cargo xtask check-deps` refuses allowing it, for the whole project. The same for what modules
  pass each other (a request's, an event's payload): a struct that can grow, not a
  function with one argument more each time.
  **Almost always a DTO** (asked 2026-12-01): more than **3 arguments besides `self`** is a
  named struct, or a few small tuples of what belongs together (`(text, scene)`,
  `(tool, title)`). `check-deps` refuses any function past it (`xtask/src/signatures.rs`):
  the list of those from before (`xtask/data/long-signatures.txt`) is empty since plan 106.
  **A tuple holds things of different kinds that go together** (`(text, scene)`, `(x, mid)`
  a coordinate); two flags or two texts (`(bool, bool)`, `(&str, &str)`) are a named struct,
  since a caller writes `(true, false)` and must remember the order (plan 123e: `check-deps`
  counts them, `xtask/data/ratchets/same-type-tuples.txt`, a list that only shrinks).
  **A function's body is at most 80 lines** (plan 123a: `long-functions.txt`, the same).
  A signature fixed from outside (a system's callback, a C function declared, another crate's
  trait method) says so right above it: `// a foreign signature: <why>` (above an
  `extern … {` block, for all of it). A tuple whose type clippy finds too complex gets a
  named `type` with its doc. Clippy's 7 stays the hard limit.
- **Small functions, early returns** (`let … else { return }`), `match` over chains of
  `if`; no `unwrap`/`expect` outside tests (clippy forbids them: handle the `None`).
- **One way of doing a thing**: before writing a helper, look for it (`codegraph explore`,
  the crate's `format`, `ds`, `kernel`); found in two places, it moves to one.
- **Reuse before writing**: a view is built from what [ui-components](ui-components.md)
  has; what a component lacks is added to the component, for everyone.
- **Agnostic examples (asked 2026-11-25):** a comment, a doc or a test never names the
  user's own files, folders, projects or identifiers (what they reported a bug with): a
  neutral example of the same shape (`docs/guide.md`, `FEATURE_ENABLED`) says the same.
- **What a user reads is never in the code**: every label, tooltip, error shown goes
  through `i18n` (`ro` and `en` together).
