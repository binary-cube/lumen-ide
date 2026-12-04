//! The `quality` module's infrastructure: a formatter's or a checker's program run (on the
//! file's text given on its stdin when it asks so), a formatted file written back, the
//! files it reads (the allowed list, a package's version) and the programs it finds.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use code_quality::{Invocation, Program, Target};

pub use process::{MAX_OUTPUT, Output, Running};

/// A run ended: the file's text it was given (if any), and what it printed.
#[derive(Debug)]
pub struct Ran {
    pub given: Option<String>,
    pub output: Output,
}

/// How a run is held: its longest time, and the list of what runs (the Task Manager's).
#[derive(Debug)]
pub struct Limits<'a> {
    pub timeout: Duration,
    pub running: &'a Arc<Running>,
}

/// `invocation` run in the project at `root`.
pub fn execute(root: &Path, invocation: &Invocation, limits: &Limits<'_>) -> Result<Ran, String> {
    let spec = match &invocation.program {
        Program::Exec(path) => process::Run::new(path, &invocation.args),
        Program::Shell(line) => match &invocation.target {
            // `{file}`: given in a variable, never written into the line.
            Target::File(file) => process::Run::shell(line)
                .env(code_quality::plan::FILE_VARIABLE, file.as_os_str().to_owned()),
            Target::Project => process::Run::shell(line),
        },
    };
    // The file's text on its stdin (a formatter prints it formatted).
    let given = match (&invocation.target, invocation.stdin) {
        (Target::File(file), true) => Some(
            std::fs::read_to_string(root.join(file))
                .map_err(|e| format!("{}: {e}", file.display()))?,
        ),
        _ => None,
    };
    let spec = match &given {
        Some(text) => spec.stdin(text.as_bytes()),
        None => spec,
    };
    let spec = spec
        .dir(root)
        .timeout(limits.timeout)
        .listed_in(Arc::clone(limits.running))
        .owner("quality");
    let output = process::run(&spec).map_err(|e| e.to_string())?;
    Ok(Ran { given, output })
}

/// `file` (relative to `root`) written as `text`.
pub fn write_back(root: &Path, file: &Path, text: &str) -> Result<(), String> {
    files::write_atomic(&root.join(file), text.as_bytes())
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// `text` kept in `path`, readable only by the user.
pub fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    files::write_private(path, text.as_bytes())
}

/// `path`'s text (`None`: it can't be read).
pub fn read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// `path` is a file.
pub fn is_file(path: &Path) -> bool {
    path.is_file()
}

/// `name` found in `PATH`.
pub fn which(name: &str) -> Option<PathBuf> {
    process::which(name)
}

/// `path` absolute, its links resolved (`None`: not there).
pub fn canonical(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok()
}
