# Recipes

## A new component

1. Look first: `ds`, `ui-components` (the table in `.claude/rules/ui-components.md`). What
   exists gets an option instead.
2. Pure work (layout, parsing, scales) in a domain crate or a pure module, tested alone.
3. In `ui-components`: its spec with today's defaults, its look from `Ctx`, its paint,
   `Control` if it has state, its accessibility node ([anatomy.md](anatomy.md)).
4. Its tests (`tests/unit/<file>.rs`), its page in `docs/ui/components/`, its row in the
   rules' table.

## An option for an existing component

1. A field in its spec (or look), a method setting it; the default keeps every caller's
   pixels as they are.
2. A test for the option, and the existing tests unchanged.
3. Its page: the option in its table.

## A module's view

Built from `ui-components` only (never `ui-workbench`): a `Viewer` whose parts are
`Control`s in one `Controls` handed as a fixed array (`with_controls`), its hits for its own
meaning, its work on its pool (`Deferred`, `host.spawn`, a `kernel::Pool`), its texts in
both locales.

## A view and its model

A view that waits on the disk, git, the network or a worker keeps what it shows in a
**model** (`reactive`, plan 104), never in channels of its own. The profiler's list and its
recording view are the example (`crates/modules/system/profiler/src/application/`).

1. **The model is plain state with tracked fields.** What a view reads is a `Tracked<T>`
   (its value and the generation it was written at); what only the model uses is a field.
   It lives in the module's `src/application/` (its domain's rules in `<module>/domain`,
   its disk and processes in `<module>/infra`).
2. **Everything that changes it is a message** (`Model::Message`: owned data): the view's
   actions (`store.send`), a worker's result (it comes back by itself), an event heard
   (`store.inbox().send` from the handler). `apply` only writes: no I/O, no call out.
3. **Work starts in `effects`**, after a batch, never during a write:
   `run.start(Work::on(POOL), (slot, version), job)`. The job's result is a message. The
   store runs each version once, cancels an older one not begun, and drops its result if it
   comes late — the model keeps no versions of its own.
4. **The view holds a `Store<M>`** (one per view; a `reactive::Shared<M>` when a project's
   service and its views share it), gives it its waker at paint (`store.set_waker`), drains
   it at its poll (`store.drain().changed` → a frame), and reads it at paint
   (`store.model().rows.get()`). Something to do once when a value changes (copy a text,
   hand nodes to a component) is a `Seen` on its stamp.
5. **Its paint says `Frames { loading: store.running() > 0, .. }`**; nothing per frame: a drain with nothing new is
   one atomic load.
6. **Tested without a window or a thread**: `Store::run_by(model, Manual)`, then
   `manual.run_all()` and `store.drain()` — the jobs run when the test says, its clock moves
   by hand.

A value shared by several windows follows each with `store.add_waker(wake)` (the
subscription returned lets it go when the window closes; a `Shared` has it too: several
views of one model, each woken).

More of what the examples settled (plan 104s–104y):

- **A project's service and its views share one model** (`reactive::Shared`, kept in a
  `PerProject` while the project is open): the views send what they show (`Watch` /
  `Unwatch`, the latter on `Drop` through the inbox), the service tells what happened from
  its worker (`inbox().send`), and the views read again by themselves — the local history's
  `Versions`, git's `ChangeSet`.
- **A quiet before the work** (asks close together read once): `run.start_after(Later {
  delay, work }, key, job)` — on the process's clock, no thread held; the test's `Manual`
  runs it once its clock is moved past.
- **State a worker must read as it's written** (a chain's step reading the responses
  before it) keeps its store under the owner's lock instead of a `Shared`, the message
  applied at once and the followers woken once the lock is let go — the HTTP client's
  `RunList`.
- **A module with its own runtime** (the databases') makes it a `kernel::work::Runner`, so
  its models run where its jobs do, by hand in its tests.
- **One result is a `Pending`, a stream is a channel that says so** (`// a stream: …` above
  it; `check-deps` counts the others). A reply that may be refused (a confirmation's "no"
  drops it) is the sender itself.

## A pane over another module's data

The way a module offers something over rows another holds, without knowing it (a chart
under a query's result, under a table's data):

1. **The pane** (the offering module): a `ResultPane` (a `Control` that paints, told its
   rows as `result_pane::Lent` — `charts_model::Tabular`, readable on a worker), contributed
   as a `ResultPaneProvider` (id, icon, title, `make`). What it needs of the host is a
   `PaneRequest` (all the rows up to a limit, a "Save As", a message); what it is, a text
   it gives (`saved`) and gets back (`restore`).
2. **The host** (the module holding rows): a `result_pane::PaneHost` — its buttons in the
   host's bar (`paint_buttons`), the split (`split`), the input (`press`, `drag`, `release`,
   `hover`, `scroll`, `key`, `text`, `tooltip`, `cursor`, `command`), the state kept
   (`new(folder, shown, spawn)`). The host writes only how it lends its rows (`lend`, with a
   version) and how it fetches all of them.
3. **The app** registers the providers from the contributions; a hidden module's
   provider goes with it. No provider: no button.

## A chart

- **Something someone reads** (hovered, zoomed, exported): `charts::Chart` with a
  `ChartLook::new(ctx, background)`, its data a `charts_model::Prepared` — from rows
  (`charts_model::prepare(spec, &tabular)`, on a worker for many) or made directly
  (`Prepared::over_time` for a history). Its value's unit through `set_format`, a fixed
  axis through `set_y_range`, which parts show through `ChartParts`.
- **A small one in a cell, a card, a widget** (hundreds a frame, no state):
  `charts::spark::sparkline` over a `PlotCache`.
- **From any data** (a JSON, an XML, an HTML table, a CSV): `data_tables::tables(name,
  text, Limits)` gives `DataTable`s, each a `Tabular`.
