//! The console's own things, as its views give them to the others' menus (plan 108): a
//! statement of the history, a console of a source. Each kind declared with an example.

/// A statement of the history, by its identity.
pub const QUERY: workbench_model::TargetKind = workbench_model::TargetKind("console.query");

/// A query console, by its identity.
pub const CONSOLE: workbench_model::TargetKind = workbench_model::TargetKind("console.console");

/// A target of `kind` known by `id` (the console's things have no file of their own to name).
pub(crate) fn target(kind: workbench_model::TargetKind, id: String) -> workbench_model::Target {
    workbench_model::Target::thing(kind, std::path::PathBuf::new(), id)
}

/// The examples' identity: fixed, so an example is the same every time it's asked.
const SAMPLE_ID: &str = "00000000-0000-4000-8000-000000000000";

/// The kinds, each with an example.
pub(crate) fn contribute(ctx: &mut extensions::ModuleContext<'_>) {
    let examples: [(_, fn() -> workbench_model::Target); 2] = [
        (QUERY, || target(QUERY, SAMPLE_ID.into())),
        (CONSOLE, || target(CONSOLE, SAMPLE_ID.into())),
    ];
    for (kind, sample) in examples {
        ctx.contribute(workbench_model::TargetKindSpec { kind, sample });
    }
}
