//! A folder's sizes as a model (the component rule): the folder, the measure shown (the kept
//! one, read first; or measured again), how far a measure has come, the folders gone into.
//! Reading what's kept and measuring are its effects, on the module's pool, through the disk's
//! port ([`SizesDisk`]): a measure is kept once done (unless it was stopped), and stops when
//! the model goes.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

use folder_sizes_domain::{ENTRIES_MOST, Node, Progress, Report, SizesDisk};

/// The pool its reads and measures run on (its threads named so in the Task Manager).
const POOL: &str = "folder-sizes";

/// What it's opened with: the folder, and the project's data folder (where measures are
/// kept; `None`: not kept).
#[derive(Debug, Clone)]
pub struct SizesData {
    pub folder: PathBuf,
    pub storage: Option<PathBuf>,
}

/// The model's state.
pub struct Sizes {
    /// The disk, as the domain's port.
    disk: Arc<dyn SizesDisk>,
    pub data: Tracked<Option<SizesData>>,
    pub report: Tracked<Option<Report>>,
    /// The folder couldn't be read.
    pub failed: Tracked<bool>,
    /// The folders gone into, from the measured one (each its index among its parent's).
    pub trail: Tracked<Vec<usize>>,
    /// A measure going on: how far it has come (written by it, read when drawn).
    pub progress: Tracked<Option<Arc<Progress>>>,
    reading: bool,
    asked: Option<Asked>,
    asks: Tracked<u64>,
    started: u64,
}

impl std::fmt::Debug for Sizes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sizes").field("data", self.data.get()).finish_non_exhaustive()
    }
}

/// A model before the module gave it the disk (it reads and measures nothing).
impl Default for Sizes {
    fn default() -> Self {
        Self::new(Arc::new(Unwired))
    }
}

/// No disk: nothing measured, nothing kept.
struct Unwired;

impl SizesDisk for Unwired {
    fn measure(&self, _: &std::path::Path, _: &Progress) -> Option<Node> {
        None
    }

    fn load(&self, _: &std::path::Path, _: &std::path::Path) -> Option<Report> {
        None
    }

    fn save(&self, _: &std::path::Path, _: &Report) -> std::io::Result<()> {
        Err(std::io::Error::other("no disk"))
    }
}

impl Sizes {
    /// A model reaching the disk through `disk`.
    pub fn new(disk: Arc<dyn SizesDisk>) -> Self {
        Self {
            disk,
            data: Tracked::default(),
            report: Tracked::default(),
            failed: Tracked::default(),
            trail: Tracked::default(),
            progress: Tracked::default(),
            reading: false,
            asked: None,
            asks: Tracked::default(),
            started: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Read,
    Measure,
}

impl Drop for Sizes {
    /// Gone: a measure going on stops.
    fn drop(&mut self) {
        if let Some(progress) = self.progress.get() {
            progress.stop.store(true, Ordering::Relaxed);
        }
    }
}

/// What changes it.
#[derive(Debug)]
pub enum SizesMessage {
    /// The folder shown: what's kept read (none kept: measured).
    Open(SizesData),
    Read(Option<Report>),
    /// Measured again.
    Measure,
    Measured(Option<Report>),
    /// Entry `i` of the folder shown gone into (a folder listed apart).
    Enter(usize),
    /// Back up to the folder `depth` steps from the measured one.
    Up(usize),
}

impl Sizes {
    /// Reading what's kept, or measuring.
    pub fn busy(&self) -> bool {
        self.reading || self.progress.get().is_some() || self.asked.is_some()
    }

    /// The folder shown now: the measured one, or the one gone into.
    pub fn node(&self) -> Option<&Node> {
        let mut node = &self.report.get().as_ref()?.root;
        for &i in self.trail.get() {
            node = node.children.get(i)?;
        }
        Some(node)
    }

    /// The names of the folders on the path (the measured one first).
    pub fn crumb_names(&self) -> Vec<String> {
        let Some(report) = self.report.get() else { return Vec::new() };
        let mut node = &report.root;
        let mut names = vec![node.name.clone()];
        for &i in self.trail.get() {
            let Some(next) = node.children.get(i) else { break };
            names.push(next.name.clone());
            node = next;
        }
        names
    }

    fn ask(&mut self, write: &mut Write, asked: Asked) {
        self.asked = Some(asked);
        self.asks.update(write, |n| *n += 1);
    }

    fn measure(&mut self, write: &mut Write) {
        if self.progress.get().is_some() || self.data.get().is_none() {
            return;
        }
        self.failed.set_if_changed(write, false);
        self.progress.set(write, Some(Arc::new(Progress::default())));
        self.ask(write, Asked::Measure);
    }

    /// `report` shown, the folders gone into kept while they're still there (by name: the
    /// indices may have moved).
    fn show(&mut self, write: &mut Write, report: Report) {
        let names = self.crumb_names();
        self.report.set(write, Some(report));
        let mut trail = Vec::new();
        let mut node = self.report.get().as_ref().map(|r| &r.root);
        for name in names.iter().skip(1) {
            let Some(here) = node else { break };
            match here.children.iter().position(|c| c.dir && !c.other && &c.name == name) {
                Some(i) => {
                    trail.push(i);
                    node = here.children.get(i);
                }
                None => break,
            }
        }
        self.trail.set(write, trail);
    }
}

impl Model for Sizes {
    type Message = SizesMessage;
    const NAME: &'static str = "folder-sizes";

    fn apply(&mut self, message: SizesMessage, write: &mut Write) {
        match message {
            SizesMessage::Open(data) => {
                let kept = data.storage.is_some();
                self.data.set(write, Some(data));
                self.report.set(write, None);
                self.trail.set(write, Vec::new());
                if kept {
                    self.ask(write, Asked::Read);
                } else {
                    self.measure(write);
                }
            }
            SizesMessage::Read(kept) => {
                self.reading = false;
                match kept {
                    Some(kept) => self.show(write, kept),
                    // None kept: measured anew (never waited for).
                    None => self.measure(write),
                }
            }
            SizesMessage::Measure => self.measure(write),
            SizesMessage::Measured(measured) => {
                self.progress.set(write, None);
                match measured {
                    Some(measured) => self.show(write, measured),
                    // Not measured: said so (unless something is shown).
                    None => self.failed.set(write, self.report.get().is_none()),
                }
            }
            SizesMessage::Enter(i) => {
                let Some(child) = self.node().and_then(|n| n.children.get(i)) else { return };
                if child.dir && !child.other && !child.children.is_empty() {
                    self.trail.update(write, |t| t.push(i));
                }
            }
            SizesMessage::Up(depth) => {
                if depth < self.trail.get().len() {
                    self.trail.update(write, |t| t.truncate(depth));
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, SizesMessage>) {
        let Some(asked) = self.asked.take() else { return };
        let Some(data) = self.data.get().clone() else { return };
        self.started += 1;
        match asked {
            Asked::Read => {
                let Some(storage) = data.storage.clone() else { return };
                self.reading = true;
                let disk = Arc::clone(&self.disk);
                let job = move || SizesMessage::Read(disk.load(&storage, &data.folder));
                // A read that fell: measured anew, never waited for.
                run.start_or(
                    Work::on(POOL),
                    ("read", self.started),
                    (job, SizesMessage::Read(None)),
                );
            }
            Asked::Measure => {
                let Some(progress) = self.progress.get().clone() else { return };
                // Kept once done: it runs even if the view closes first (a stop ends it).
                let disk = Arc::clone(&self.disk);
                let job = move || SizesMessage::Measured(measure(disk.as_ref(), &data, &progress));
                // A measure that fell: said so (unless something is shown).
                let gave = SizesMessage::Measured(None);
                run.start_kept_or(Work::on(POOL), ("measure", self.started), (job, gave));
            }
        }
    }
}

/// `data`'s folder measured (counted in `progress` as it goes), then kept unless stopped.
fn measure(disk: &dyn SizesDisk, data: &SizesData, progress: &Progress) -> Option<Report> {
    let started = Instant::now();
    let measured = disk.measure(&data.folder, progress).map(|root| Report {
        path: data.folder.clone(),
        at: kernel::clock::unix_now(),
        took_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        partial: progress.entries.load(Ordering::Relaxed) >= ENTRIES_MOST,
        unreadable: progress.unreadable.load(Ordering::Relaxed),
        root,
    });
    let stopped = progress.stop.load(Ordering::Relaxed);
    // A file's measure isn't kept: it's made again at once, and a file analyzed now and then
    // leaves nothing behind in the project's data.
    let measured_file = measured.as_ref().is_some_and(|m| !m.root.dir);
    if let (Some(measured), Some(storage), false) =
        (&measured, &data.storage, stopped || measured_file)
        && let Err(e) = disk.save(storage, measured)
    {
        tracing::warn!(error = %e, "a folder's sizes weren't kept");
    }
    measured
}

#[cfg(test)]
#[path = "../../tests/unit/application/sizes.rs"]
mod tests;
