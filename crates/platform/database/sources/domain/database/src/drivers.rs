//! The drivers there are: each module bringing one contributes its [`DriverFactory`] (and,
//! for a file-based engine, the [`DataFiles`] it opens); whoever opens a source makes the
//! load's [`Drivers`] from them and finds its driver by id — the explorer never depends on a
//! driver's module. Nothing of a driver runs until a connection opens.
//!
//! Drivers found at run time (an external driver's manifest, read from disk) come from a
//! [`DriverSource`] their module contributes: asked the first time the drivers are —
//! nothing is looked for before a driver is needed.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use crate::DriverFactory;

/// Whether a file's first bytes are those a driver opens.
pub type HeadMatch = Arc<dyn Fn(&[u8]) -> bool + Send + Sync>;

/// The files a driver opens by themselves (a SQLite database, a CSV file): their
/// extensions, and what their first bytes must be — told without reading the whole file.
#[derive(Clone)]
pub struct DataFiles {
    /// The driver's id ([`DriverFactory::id`]).
    pub driver: Cow<'static, str>,
    /// Lowercase, without the dot (`sqlite`, `db`).
    pub extensions: Vec<Cow<'static, str>>,
    /// How many of the first bytes [`Self::matches`] looks at (0: the extension is enough).
    pub head: usize,
    /// Whether a file starting with these bytes (up to [`Self::head`] of them) is one.
    pub matches: HeadMatch,
    /// The files are text (a CSV): their data is shown beside their editable text, not
    /// instead of it.
    pub text: bool,
}

impl std::fmt::Debug for DataFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataFiles")
            .field("driver", &self.driver)
            .field("extensions", &self.extensions)
            .field("head", &self.head)
            .field("text", &self.text)
            .finish_non_exhaustive()
    }
}

impl DataFiles {
    /// A driver's files: known by `extensions`, then by what `matches` says of their first
    /// `head` bytes.
    pub fn new(
        (driver, extensions): (&'static str, &'static [&'static str]),
        (head, matches): (usize, fn(&[u8]) -> bool),
        text: bool,
    ) -> Self {
        Self {
            driver: Cow::Borrowed(driver),
            extensions: extensions.iter().map(|e| Cow::Borrowed(*e)).collect(),
            head,
            matches: Arc::new(matches),
            text,
        }
    }

    /// Files known by `extensions` (any case) and starting with `prefix` (anything, if
    /// empty): what an external driver's manifest says of its files.
    pub fn starting_with(
        (driver, extensions): (String, Vec<String>),
        prefix: Vec<u8>,
        text: bool,
    ) -> Self {
        Self {
            driver: Cow::Owned(driver),
            extensions: extensions.into_iter().map(|e| Cow::Owned(e.to_lowercase())).collect(),
            head: prefix.len(),
            matches: Arc::new(move |head: &[u8]| head.starts_with(&prefix)),
            text,
        }
    }

    /// No files (the view of a source that isn't a file).
    pub fn none() -> Self {
        Self {
            driver: Cow::Borrowed(""),
            extensions: Vec::new(),
            head: 0,
            matches: Arc::new(|_| false),
            text: false,
        }
    }

    /// `path` has one of the extensions (any case).
    pub fn has_extension(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| self.extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
    }

    /// `path`, starting with `head`, is one of these files.
    pub fn recognizes(&self, path: &Path, head: &[u8]) -> bool {
        self.has_extension(path) && (self.matches)(head)
    }
}

/// Drivers found at run time (an external driver's manifest, read from disk), contributed by
/// the module that looks for them: asked the first time the drivers are, what it found kept
/// by it (nothing is looked for before a driver is needed).
pub trait DriverSource: Send + Sync {
    /// The drivers it found and the files they open (looked for once, then kept).
    fn found(&self) -> Found;
}

/// What a [`DriverSource`] found.
#[derive(Clone, Default)]
pub struct Found {
    pub factories: Vec<DriverFactory>,
    pub files: Vec<DataFiles>,
}

impl std::fmt::Debug for Found {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Found").field("factories", &self.factories.len()).finish_non_exhaustive()
    }
}

/// The drivers of a load: those the modules contributed, the files they open, and the
/// sources finding more at run time — made by whoever opens a source from the load's lists
/// ([`Drivers::of`]), never a registry in a `static`. One of an id is kept (the last); a
/// driver found at run time never takes the place of one the modules gave.
#[derive(Clone, Default)]
pub struct Drivers {
    factories: Vec<DriverFactory>,
    files: Vec<DataFiles>,
    sources: Vec<Arc<dyn DriverSource>>,
}

impl std::fmt::Debug for Drivers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Drivers")
            .field("factories", &self.factories.len())
            .field("sources", &self.sources.len())
            .finish_non_exhaustive()
    }
}

impl Drivers {
    /// The drivers the load's modules gave (`loaded`: their factories, files and sources).
    pub fn of(loaded: &extensions::Loaded) -> Self {
        Self::new(loaded.all(), loaded.all(), loaded.all())
    }

    /// The drivers of `factories` (one per id, the last kept), the files they open (one per
    /// driver, the last kept), and `sources` asked for more at run time.
    pub fn new(
        factories: Vec<DriverFactory>,
        files: Vec<DataFiles>,
        sources: Vec<Arc<dyn DriverSource>>,
    ) -> Self {
        let mut drivers = Self { factories: Vec::new(), files: Vec::new(), sources };
        for factory in factories {
            drivers = drivers.with(factory);
        }
        for files in files {
            drivers = drivers.with_files(files);
        }
        drivers
    }

    /// The same with `factory` too (one of its id replaced): a test's, a snapshot's own.
    pub fn with(mut self, factory: DriverFactory) -> Self {
        self.factories.retain(|f| f.id != factory.id);
        self.factories.push(factory);
        self
    }

    /// The same with the files `files` opens (those of its driver replaced).
    pub fn with_files(mut self, files: DataFiles) -> Self {
        self.files.retain(|f| f.driver != files.driver);
        self.files.push(files);
        self
    }

    /// What the sources found (asked here: the first time they look, then kept by them).
    fn found(&self) -> Found {
        let mut found = Found::default();
        for source in &self.sources {
            let more = source.found();
            for factory in more.factories {
                let taken =
                    self.factories.iter().chain(&found.factories).any(|f| f.id == factory.id);
                if !taken {
                    found.factories.push(factory);
                }
            }
            found.files.extend(more.files);
        }
        found
    }

    /// Every driver: the modules', then those found at run time (the `+` menu's list).
    pub fn all(&self) -> Vec<DriverFactory> {
        let mut all = self.factories.clone();
        all.extend(self.found().factories);
        all
    }

    /// The driver `id` (a source's [`crate::DataSource::driver`]).
    pub fn find(&self, id: &str) -> Option<DriverFactory> {
        if let Some(own) = self.factories.iter().find(|f| f.id == id) {
            return Some(own.clone());
        }
        self.found().factories.into_iter().find(|f| f.id == id)
    }

    /// The files the drivers open.
    pub fn files(&self) -> Vec<DataFiles> {
        let mut files = self.files.clone();
        for more in self.found().files {
            if files.iter().all(|f| f.driver != more.driver) {
                files.push(more);
            }
        }
        files
    }

    /// Which driver opens `path` by itself: one whose extension it has and whose first bytes
    /// it starts with — `head(n)` reads at most `n` of them (through the caller's port),
    /// only when an extension matched; `None` if it can't be read.
    pub fn for_file(
        &self,
        path: &Path,
        head: impl FnOnce(usize) -> Option<Vec<u8>>,
    ) -> Option<DataFiles> {
        let candidates: Vec<DataFiles> =
            self.files().into_iter().filter(|f| f.has_extension(path)).collect();
        let len = candidates.iter().map(|f| f.head).max()?;
        let bytes = if len == 0 { Vec::new() } else { head(len)? };
        candidates.into_iter().find(|f| (f.matches)(&bytes))
    }
}

#[cfg(test)]
#[path = "../tests/unit/drivers.rs"]
mod tests;
