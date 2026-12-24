//! The `quality` module's infrastructure: the domain's port answered by the local system
//! ([`Local`]): a formatter's or a checker's program run (on the file's text given on its
//! stdin when it asks so), a formatted file written back, the files it reads (the allowed
//! list, a package's version) and the programs it finds.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use code_quality::{Invocation, Program, Target, ToolOutput};
use kernel::{Failure, FailureKind};
use quality_domain::Ran;

pub use process::Running;

/// The local system, answering the module's port; it lists what it runs in `running` (the
/// Task Manager's).
#[derive(Debug, Default)]
pub struct Local {
    running: Arc<Running>,
}

impl Local {
    /// The programs it runs now.
    pub fn running(&self) -> &Arc<Running> {
        &self.running
    }
}

impl quality_domain::Outside for Local {
    fn execute(
        &self,
        root: &Path,
        invocation: &Invocation,
        timeout: Duration,
    ) -> Result<Ran, Failure> {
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
            (Target::File(file), true) => {
                Some(std::fs::read_to_string(root.join(file)).map_err(|e| in_file(file, &e))?)
            }
            _ => None,
        };
        let spec = match &given {
            Some(text) => spec.stdin(text.as_bytes()),
            None => spec,
        };
        let spec =
            spec.dir(root).timeout(timeout).listed_in(Arc::clone(&self.running)).owner("quality");
        let out = process::run(&spec)
            .map_err(|e| Failure::new(FailureKind::Other).detail(e.to_string()))?;
        let output = ToolOutput { code: out.code, stdout: out.stdout, stderr: out.stderr };
        Ok(Ran { given, output })
    }

    fn output_most(&self) -> usize {
        process::MAX_OUTPUT
    }

    fn write_back(&self, root: &Path, file: &Path, text: &str) -> Result<(), Failure> {
        files::write_atomic(&root.join(file), text.as_bytes()).map_err(|e| in_file(file, &e))
    }

    fn write_private(&self, path: &Path, text: &str) -> Result<(), Failure> {
        Ok(files::write_private(path, text.as_bytes())?)
    }

    fn read_text(&self, path: &Path) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn which(&self, name: &str) -> Option<PathBuf> {
        process::which(name)
    }

    fn canonical(&self, path: &Path) -> Option<PathBuf> {
        path.canonicalize().ok()
    }
}

/// `error` on `file`, its detail naming the file as the user is told it (`a.php: …`).
fn in_file(file: &Path, error: &std::io::Error) -> Failure {
    Failure::from(std::io::Error::from(error.kind())).detail(format!("{}: {error}", file.display()))
}
