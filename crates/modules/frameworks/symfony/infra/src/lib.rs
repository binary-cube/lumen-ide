//! The `fw-symfony` module's infrastructure: PHP found on this computer, the project's console
//! run (one command a bundle, each with its time), a file read and written.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// PHP on this computer: the shell's, else where it usually is (`usual`).
pub(crate) fn php(usual: &[&str]) -> Option<PathBuf> {
    process::which("php").or_else(|| usual.iter().map(PathBuf::from).find(|p| p.is_file()))
}

/// Whether `path` is a file.
pub(crate) fn is_file(path: &Path) -> bool {
    path.is_file()
}

/// `path`'s text, or why it can't be read.
/// `text` written to `path`, its folder made first.
pub(crate) fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, text).map_err(|e| e.to_string())
}

/// The project's console at `root`, run by `php`, each command given at most `timeout`.
#[derive(Debug, Clone, Copy)]
pub struct Console<'a> {
    pub root: &'a Path,
    pub php: &'a Path,
    pub timeout: Duration,
}

impl Console<'_> {
    /// Each of `commands` run: what the successful ones printed (one after the other) and how
    /// many they were, or why none was (the last failure said; a run that couldn't start ends
    /// it).
    pub fn each(&self, commands: Vec<Vec<String>>) -> Result<(String, usize), String> {
        let (mut all, mut read, mut last_error) = (String::new(), 0, None);
        for args in commands {
            let run = process::Run::new(self.php, &args)
                .dir(self.root)
                .timeout(self.timeout)
                .owner("symfony");
            match process::run(&run) {
                Ok(out) if out.success() => {
                    all.push_str(&out.stdout);
                    all.push('\n');
                    read += 1;
                }
                // Some bundles have no options.
                Ok(out) => last_error = Some(out.summary()),
                Err(e) => return Err(format!("{e:?}")),
            }
        }
        if read == 0 {
            return Err(last_error.unwrap_or_default());
        }
        Ok((all, read))
    }
}

/// The local system, as the module's domain asks it ([`fw_symfony_domain::Outside`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct Local;

impl fw_symfony_domain::Outside for Local {
    fn php(&self, usual: &[&str]) -> Option<PathBuf> {
        php(usual)
    }

    fn is_file(&self, path: &Path) -> bool {
        is_file(path)
    }

    fn read_text(&self, path: &Path) -> Result<String, kernel::Failure> {
        std::fs::read_to_string(path).map_err(kernel::Failure::from)
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), kernel::Failure> {
        write(path, text)
            .map_err(|why| kernel::Failure::new(kernel::FailureKind::Other).detail(why))
    }
}
