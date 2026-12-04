//! The HTTP client's own things, as its views give them to the others' menus (plan 108): a
//! request of a `.http` file, an environment. Each kind declared with an example.

use std::path::PathBuf;

/// A request, its file's, by its place in the file.
pub const REQUEST: workbench_model::TargetKind = workbench_model::TargetKind("http.request");

/// An environment, by its name.
pub const ENVIRONMENT: workbench_model::TargetKind =
    workbench_model::TargetKind("http.environment");

/// Request `index` of the file at `file`.
pub(crate) fn request(file: PathBuf, index: usize) -> workbench_model::Target {
    workbench_model::Target::thing(REQUEST, file, index.to_string())
}

/// Environment `name` (the environments have no file of their own to name here).
pub(crate) fn environment(name: String) -> workbench_model::Target {
    workbench_model::Target::thing(ENVIRONMENT, PathBuf::new(), name)
}

/// The kinds, each with an example.
pub(crate) fn contribute(ctx: &mut extensions::ModuleContext<'_>) {
    let examples: [(_, fn() -> workbench_model::Target); 2] = [
        (REQUEST, || request("/project/api.http".into(), 0)),
        (ENVIRONMENT, || environment("dev".into())),
    ];
    for (kind, sample) in examples {
        ctx.contribute(workbench_model::TargetKindSpec { kind, sample });
    }
}
