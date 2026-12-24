//! The code-templates module's infrastructure: the templates' folders on disk (the config
//! folder's for the global ones, the project's data folder's for its own), read with limits.

use std::path::{Path, PathBuf};

use code_templates_domain::{FileProblem, Scope, TemplateFile, TemplateStore};
use files::bounded::{Read, file, files_of};
use kernel::{Failure, FailureKind};

/// The templates' folder's name, in the config folder and in a project's data folder.
pub const DIR: &str = "templates";
/// The templates' files' extension.
pub const EXTENSION: &str = "toml";
/// The most files read from a folder.
pub const MAX_FILES: usize = 200;

/// The templates' folders on disk: the global one and the project's (none: not there), and
/// the project's root (its data folder is made only while it's there).
#[derive(Debug, Clone, Default)]
pub struct FsStore {
    pub global: Option<PathBuf>,
    pub project: Option<PathBuf>,
    root: Option<PathBuf>,
}

impl FsStore {
    /// The folders of the project at `root` (if any) and the config folder's.
    pub fn new(root: Option<&std::path::Path>, config: Option<PathBuf>) -> Self {
        Self {
            global: config.map(|c| c.join(DIR)),
            project: root.map(|r| kernel::paths::project_data(r).join(DIR)),
            root: root.map(std::path::Path::to_path_buf),
        }
    }

    fn dir(&self, scope: Scope) -> Option<&PathBuf> {
        match scope {
            Scope::BuiltIn => None,
            Scope::Global => self.global.as_ref(),
            Scope::Project => self.project.as_ref(),
        }
    }

    /// Where file `file` of `scope` is: a plain file's name of ours (no folder, not hidden,
    /// our extension), in a place this store has.
    fn path(&self, scope: Scope, file: &str) -> Result<PathBuf, Failure> {
        let plain = !file.is_empty()
            && !file.starts_with('.')
            && !file.contains(['/', '\\', ':'])
            && file.ends_with(&format!(".{EXTENSION}"));
        if !plain {
            return Err(Failure::new(FailureKind::Invalid).detail("not a template file's name"));
        }
        let dir = self
            .dir(scope)
            .ok_or_else(|| Failure::new(FailureKind::Missing).detail("no such place"))?;
        Ok(dir.join(file))
    }
}

impl TemplateStore for FsStore {
    fn files(&self, scope: Scope) -> (Vec<(String, String)>, Vec<FileProblem>) {
        let Some(dir) = self.dir(scope) else { return (Vec::new(), Vec::new()) };
        let longest = code_intelligence::templates::MAX_FILE;
        let mut read = Vec::new();
        let mut problems = Vec::new();
        for (path, file) in files_of(dir, (EXTENSION, MAX_FILES, longest)) {
            let name = kernel::paths::file_name(&path);
            let message = match file {
                Read::Text(text) => {
                    read.push((name, text));
                    continue;
                }
                Read::TooLong => format!("longer than {longest} bytes"),
                Read::NotText => "not text".to_owned(),
            };
            problems.push(FileProblem { file: name, line: 0, message });
        }
        (read, problems)
    }

    fn write(
        &self,
        scope: Scope,
        TemplateFile { name: file, text }: TemplateFile<'_>,
    ) -> Result<(), Failure> {
        let path = self.path(scope, file)?;
        let written = match (scope, &self.root, path.parent()) {
            // The project's data folder made only while the project is there.
            (Scope::Project, Some(root), Some(dir)) => kernel::paths::make_project_dir(root, dir)
                .and_then(|()| files::write_atomic_into(&path, text.as_bytes())),
            _ => files::write_atomic(&path, text.as_bytes()),
        };
        written.map_err(Failure::from)
    }

    fn remove(&self, scope: Scope, file: &str) -> Result<(), Failure> {
        let path = self.path(scope, file)?;
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Failure::from(e)),
            _ => Ok(()),
        }
    }

    fn read_given(&self, path: &Path) -> Result<String, Failure> {
        let longest = code_intelligence::templates::MAX_FILE;
        match file(path, longest) {
            Read::Text(text) => Ok(text),
            Read::TooLong => {
                Err(Failure::new(FailureKind::TooLarge)
                    .detail(format!("longer than {longest} bytes")))
            }
            Read::NotText => Err(Failure::new(FailureKind::NotText)),
        }
    }

    fn write_given(&self, path: &Path, text: &str) -> Result<(), Failure> {
        files::write_atomic(path, text.as_bytes()).map_err(Failure::from)
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
