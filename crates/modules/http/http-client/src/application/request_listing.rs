//! The request tree's listing as a model (the component rule): the project's requests'
//! files and the collections' folders, read again when the project's files changed or the
//! tree wrote something itself, and what it just made (found and selected once read).
//!
//! The read is its effect, on `http-list`, one at a time: asked again while one runs, it's
//! read once more after (never a read per write of a burst). The tree's own writes tell it
//! through its inbox, from any thread. One that falls keeps the listing before.

use std::path::Path;
use std::sync::Arc;

use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};
use workbench_model::ProjectQueries;

use crate::collections::{self, Listing};

/// The pool the listing is read on.
pub const POOL: &str = "http-list";

/// What the tree made, to be found once it's read again: a request (its file, relative, and
/// its place in it) or a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Made {
    Request(String, usize),
    Folder(String),
}

/// A name the tree changed, shown at once: until a read that started after its write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renamed {
    /// Request `request` of file `file` (relative) is now called `label`.
    Request { file: String, request: usize, label: String },
    /// Folder `from` (relative) is now `to`: its files and folders under it too.
    Folder { from: String, to: String },
}

impl Renamed {
    /// `listing` as it'll be once the name is written.
    fn over(&self, mut listing: Listing) -> Listing {
        match self {
            Self::Request { file, request, label } => {
                let found = listing.files.iter_mut().find(|f| f.path == *file);
                if let Some(listed) = found.and_then(|f| f.requests.get_mut(*request)) {
                    listed.label.clone_from(label);
                }
            }
            Self::Folder { from, to } => {
                let moved = |path: &mut String| {
                    let rest = path.strip_prefix(from.as_str());
                    if let Some(rest) = rest.filter(|r| r.is_empty() || r.starts_with('/')) {
                        *path = format!("{to}{rest}");
                    }
                };
                listing.folders.iter_mut().for_each(moved);
                listing.files.iter_mut().for_each(|f| moved(&mut f.path));
            }
        }
        listing
    }
}

/// The model's state.
#[derive(Default)]
pub struct RequestListing {
    queries: Option<Arc<dyn ProjectQueries>>,
    /// The project's generation last read; something written since (read again).
    generation: Option<u64>,
    stale: bool,
    /// Each write it was told of (its owner asks for fresher project data).
    pub wrote: Tracked<u64>,
    reading: bool,
    asked: bool,
    reads: u64,
    /// The listing read last.
    pub listing: Tracked<Arc<Listing>>,
    /// What it made, waiting for a read that has it (the one going: what it was started
    /// with), then given once.
    made: Option<Made>,
    read_with: Option<Made>,
    pub found: Tracked<Option<Handoff<Made>>>,
    /// Another project shown (the tree's folds go): counted.
    pub switched: Tracked<u64>,
    /// The writes told (`Stale`), and how many the read going had seen when it started.
    stales: u64,
    read_stales: u64,
    /// A name changed and shown before it's read, with the count of writes after which a
    /// read has it from the disk (its own write's `Stale`).
    renamed: Option<(u64, Renamed)>,
    /// The files the tree's writes wrote, as each ended, until told.
    pub written: Vec<std::path::PathBuf>,
}

impl std::fmt::Debug for RequestListing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestListing").field("reads", &self.reads).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum ListingMessage {
    /// The project's queries (asked again: fresher ones), or another project's (read from
    /// nothing; told by `switched`).
    Project(Option<Arc<dyn ProjectQueries>>),
    /// Read again if the project's files changed since or it's stale (each paint and poll).
    Look,
    /// Something was written: read again.
    Stale,
    /// The tree wrote these files (absolute): read again, and told to whoever shows one.
    Wrote(Vec<std::path::PathBuf>),
    /// The files written were told.
    WroteTold,
    /// It made this (found by the next read that has it).
    Made(Made),
    /// A name changed: shown now, its write's `Stale` coming next.
    Renamed(Renamed),
    Read(u64, Option<Listing>),
    /// The listing as given (tests).
    #[cfg(test)]
    Set(Listing),
}

impl std::fmt::Debug for ListingMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Self::Project(_) => "Project",
            Self::Look => "Look",
            Self::Stale => "Stale",
            Self::Wrote(_) => "Wrote",
            Self::WroteTold => "WroteTold",
            Self::Made(_) => "Made",
            Self::Renamed(_) => "Renamed",
            Self::Read(..) => "Read",
            #[cfg(test)]
            Self::Set(_) => "Set",
        };
        f.write_str(name)
    }
}

impl RequestListing {
    /// The project's queries, as last given.
    pub fn queries(&self) -> Option<&Arc<dyn ProjectQueries>> {
        self.queries.as_ref()
    }
}

impl Model for RequestListing {
    type Message = ListingMessage;
    const NAME: &'static str = "http-request-listing";

    fn apply(&mut self, message: ListingMessage, write: &mut Write) {
        match message {
            ListingMessage::Project(queries) => {
                let other = match (&self.queries, &queries) {
                    (Some(a), Some(b)) => a.root() != b.root(),
                    (a, b) => a.is_some() != b.is_some(),
                };
                if other {
                    self.generation = None;
                    self.listing.set(write, Arc::default());
                    self.switched.update(write, |n| *n += 1);
                }
                self.queries = queries;
            }
            ListingMessage::Look => {}
            ListingMessage::Stale => {
                self.stales += 1;
                self.stale = true;
                self.wrote.update(write, |n| *n += 1);
            }
            ListingMessage::Wrote(files) => {
                self.written.extend(files);
                self.stales += 1;
                self.stale = true;
                self.wrote.update(write, |n| *n += 1);
            }
            ListingMessage::WroteTold => self.written.clear(),
            ListingMessage::Made(made) => self.made = Some(made),
            ListingMessage::Renamed(renamed) => {
                let shown = renamed.over(self.listing.get().as_ref().clone());
                self.listing.set(write, Arc::new(shown));
                self.renamed = Some((self.stales + 1, renamed));
            }
            ListingMessage::Read(n, listing) => {
                if n != self.reads {
                    return;
                }
                self.reading = false;
                let Some(mut listing) = listing else { return };
                // A name changed: kept over a read that started before its write was done.
                match self.renamed.take() {
                    Some((after, renamed)) if self.read_stales < after => {
                        listing = renamed.over(listing);
                        self.renamed = Some((after, renamed));
                    }
                    _ => {}
                }
                self.listing.set(write, Arc::new(listing));
                if self.made.is_some() && self.made == self.read_with {
                    let made = self.made.take();
                    self.found.set(write, made.map(Handoff::new));
                }
            }
            #[cfg(test)]
            ListingMessage::Set(listing) => self.listing.set(write, Arc::new(listing)),
        }
        // One read at a time: what's asked meanwhile waits for it.
        if self.reading {
            return;
        }
        let Some(queries) = &self.queries else { return };
        let generation = queries.generation();
        if self.stale || self.generation != Some(generation) {
            self.stale = false;
            self.generation = Some(generation);
            self.asked = true;
            self.reading = true;
            self.reads += 1;
            self.read_stales = self.stales;
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ListingMessage>) {
        if !std::mem::take(&mut self.asked) {
            return;
        }
        let Some(queries) = self.queries.clone() else { return };
        let n = self.reads;
        self.read_with = self.made.clone();
        // The file it just made: in the list whatever the project's list says yet (it's
        // made again in the background; one outside the collections' folder isn't walked).
        let made = match &self.made {
            Some(Made::Request(path, _)) => Some(path.clone()),
            _ => None,
        };
        let job = move || ListingMessage::Read(n, Some(listed(queries.as_ref(), made)));
        run.start_or(Work::on(POOL), ("read", n), (job, ListingMessage::Read(n, None)));
    }
}

/// The project's requests' files (each once, `made` among them), read, and the
/// collections' folders.
fn listed(queries: &dyn ProjectQueries, made: Option<String>) -> Listing {
    let root = queries.root();
    // Only the requests' files of the project's list (not a copy of all its paths).
    let requests = |f: &str| {
        Path::new(f)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| crate::EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
    };
    let mut list: Vec<String> =
        queries.file_list().iter().filter(|f| requests(f)).cloned().collect();
    let mut seen: std::collections::HashSet<String> = list.iter().cloned().collect();
    // The file just made, and the collections' folder from the disk: an empty collection,
    // or a file just made, isn't in the index yet.
    let (folders, files) = collections::walk(&root, collections::COLLECTIONS);
    for file in made.into_iter().chain(files) {
        if seen.insert(file.clone()) {
            list.push(file);
        }
    }
    let files = collections::read(&list, crate::EXTENSIONS, &|p| {
        queries.read_source(p).or_else(|| crate::files().read_text(&root.join(p)))
    });
    Listing { files, folders }
}
