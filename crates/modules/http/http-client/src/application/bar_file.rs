//! A `.http` file's bar as a model (the component rule): the environments' names of its
//! folder as last read, and the editor's text read (its requests) for the version last
//! asked.
//!
//! Reading the names and reading a big text are its effects: the names on the runs' pool
//! (`http-run`), a text on the views' (a small one is read where it's asked, at once). The
//! newest asking wins; one that falls leaves what was read before.

use std::path::PathBuf;
use std::sync::Arc;

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

use crate::application::response::POOL as VIEWS_POOL;

/// A text read: its version, the text, its requests.
pub type Parsed = (u64, Arc<str>, Arc<http_requests::HttpFile>);

/// The model's state.
pub struct BarFile {
    file: PathBuf,
    root: Option<PathBuf>,
    /// The environments' names (a read asked).
    pub names: Tracked<Vec<String>>,
    names_asked: bool,
    reads: u64,
    /// The text read last (its version `u64::MAX` before any).
    pub parsed: Tracked<Parsed>,
    asked: Option<(u64, Arc<str>)>,
    parses: u64,
    asks: Tracked<u64>,
}

impl std::fmt::Debug for BarFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BarFile").field("file", &self.file).finish_non_exhaustive()
    }
}

/// What changes it.
#[derive(Debug)]
pub enum BarMessage {
    /// The environments' names read again.
    ReadNames,
    Names(u64, Option<Vec<String>>),
    /// The editor's text (version `.0`) read on the views' pool (a big one).
    Parse(u64, Arc<str>),
    /// The text read (here, a small one; or the pool's answer to parse `n`).
    Parsed(Option<u64>, Parsed),
}

impl BarFile {
    /// The bar of `file` (in the project at `root`), its names to read.
    pub fn new(file: PathBuf, root: Option<PathBuf>) -> Self {
        Self {
            file,
            root,
            names: Tracked::default(),
            names_asked: false,
            reads: 0,
            parsed: Tracked::new((u64::MAX, Arc::from(""), Arc::default())),
            asked: None,
            parses: 0,
            asks: Tracked::default(),
        }
    }
}

impl Model for BarFile {
    type Message = BarMessage;
    const NAME: &'static str = "http-bar";

    fn apply(&mut self, message: BarMessage, write: &mut Write) {
        match message {
            BarMessage::ReadNames => {
                self.names_asked = true;
                self.reads += 1;
                self.asks.update(write, |n| *n += 1);
            }
            BarMessage::Names(n, names) => {
                if let Some(names) = names.filter(|_| n == self.reads) {
                    self.names.set_if_changed(write, names);
                }
            }
            BarMessage::Parse(version, text) => {
                self.parses += 1;
                self.asked = Some((version, text));
                self.asks.update(write, |n| *n += 1);
            }
            BarMessage::Parsed(n, parsed) => {
                // A small text read here: what a big one's parse would bring is old now.
                match n {
                    None => self.parses += 1,
                    Some(n) if n != self.parses => return,
                    Some(_) => {}
                }
                self.parsed.set(write, parsed);
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, BarMessage>) {
        if std::mem::take(&mut self.names_asked) {
            let (file, root, n) = (self.file.clone(), self.root.clone(), self.reads);
            let job = move || {
                let environments = http_environments::of(&file, root.as_deref());
                BarMessage::Names(n, Some(environments.names().map(str::to_owned).collect()))
            };
            run.start_or(
                Work::on(crate::job::THREAD),
                ("names", n),
                (job, BarMessage::Names(n, None)),
            );
        }
        if let Some((version, text)) = self.asked.take() {
            let n = self.parses;
            let before = self.parsed.get().clone();
            let job = move || {
                let parsed = Arc::new(http_requests::parse(&text));
                BarMessage::Parsed(Some(n), (version, text, parsed))
            };
            run.start_or(
                Work::on(VIEWS_POOL),
                ("parse", n),
                (job, BarMessage::Parsed(Some(n), before)),
            );
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/bar_file.rs"]
mod tests;
