//! The console's domain: a jump's filter over the consoles (their names, then their texts,
//! matched fuzzily; the line that matched said) and the port the consoles' files are read
//! through ([`ConsoleFiles`]). Pure: the files are the infrastructure's.

pub mod jump;

/// The consoles' files as the module reads them.
pub trait ConsoleFiles: Send + Sync + std::fmt::Debug {
    /// The first [`jump::TEXT_MAX`] bytes of `file` as text (nothing when it can't be read).
    fn head(&self, file: &std::path::Path) -> String;
    /// Something is at `path`.
    fn exists(&self, path: &std::path::Path) -> bool;
    /// `path` is a file.
    fn is_file(&self, path: &std::path::Path) -> bool;
}

/// No disk (a model before the module wired it): every text empty.
#[derive(Debug, Default, Clone, Copy)]
pub struct Unwired;

impl ConsoleFiles for Unwired {
    fn head(&self, _: &std::path::Path) -> String {
        String::new()
    }

    fn exists(&self, _: &std::path::Path) -> bool {
        false
    }

    fn is_file(&self, _: &std::path::Path) -> bool {
        false
    }
}

/// The port as a view holds it: the files given by the module's wiring, or none yet.
#[derive(Debug, Clone)]
pub struct Files(pub std::sync::Arc<dyn ConsoleFiles>);

impl Default for Files {
    fn default() -> Self {
        Self(std::sync::Arc::new(Unwired))
    }
}
