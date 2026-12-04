//! What a project's local history holds, as the settings show it (the component rule): its
//! bytes and versions, counted in the background (a history can be many thousands of
//! files) and counted again when the figure is older than [`FRESH`] or the history was
//! deleted. One project's figure at a time: the one the settings last asked about.
//!
//! The count is its effect, on `history-usage`, one at a time; one that falls leaves the
//! figure before (counted again at the next ask).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

/// The pool the history is counted on.
pub const POOL: &str = "history-usage";

/// A count older than this is made again (the history grows as files are saved).
pub const FRESH: Duration = Duration::from_secs(10);

/// Bytes and versions kept.
pub type Figure = (u64, usize);

/// How a history's folder is counted (the module's infrastructure).
pub type Counter = Arc<dyn Fn(&Path) -> Figure + Send + Sync>;

/// The model's state.
pub struct HistoryUsage {
    count: Counter,
    /// The folder asked about, its figure as last counted (`None`: the first count runs),
    /// when it was counted.
    dir: Option<PathBuf>,
    pub figure: Tracked<Option<Figure>>,
    at: Option<Instant>,
    counting: bool,
    asked: bool,
    counts: u64,
    asks: Tracked<u64>,
}

impl std::fmt::Debug for HistoryUsage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HistoryUsage").field("figure", self.figure.get()).finish_non_exhaustive()
    }
}

/// What changes it.
#[derive(Debug)]
pub enum UsageMessage {
    /// The settings show folder `dir`'s figure (counted if it's old, another's let go).
    Ask(PathBuf),
    Counted(u64, Option<Figure>),
    /// Folder `dir` was deleted: counted again at the next ask.
    Forget(PathBuf),
}

impl HistoryUsage {
    pub fn new(count: Counter) -> Self {
        Self {
            count,
            dir: None,
            figure: Tracked::default(),
            at: None,
            counting: false,
            asked: false,
            counts: 0,
            asks: Tracked::default(),
        }
    }

    /// Folder `dir`'s figure as last counted, from memory only.
    pub fn of(&self, dir: &Path) -> Option<Figure> {
        (self.dir.as_deref() == Some(dir)).then(|| *self.figure.get()).flatten()
    }
}

impl Model for HistoryUsage {
    type Message = UsageMessage;
    const NAME: &'static str = "history-usage";

    fn apply(&mut self, message: UsageMessage, write: &mut Write) {
        match message {
            UsageMessage::Ask(dir) => {
                if self.dir.as_ref() != Some(&dir) {
                    // Another project's figure goes; a count of it, late, is let go.
                    self.dir = Some(dir);
                    self.figure.set_if_changed(write, None);
                    self.at = None;
                    self.counting = false;
                    self.counts += 1;
                }
                let old = self.at.is_none_or(|at| at.elapsed() >= FRESH);
                if old && !self.counting {
                    self.counting = true;
                    self.asked = true;
                    self.counts += 1;
                    self.asks.update(write, |n| *n += 1);
                }
            }
            UsageMessage::Counted(n, figure) => {
                if n != self.counts {
                    return;
                }
                self.counting = false;
                if let Some(figure) = figure {
                    self.at = Some(Instant::now());
                    self.figure.set_if_changed(write, Some(figure));
                }
            }
            UsageMessage::Forget(dir) => {
                if self.dir.as_ref() == Some(&dir) {
                    self.at = None;
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, UsageMessage>) {
        if !std::mem::take(&mut self.asked) {
            return;
        }
        let Some(dir) = self.dir.clone() else { return };
        let (n, count) = (self.counts, Arc::clone(&self.count));
        let job = move || UsageMessage::Counted(n, Some(count(&dir)));
        run.start_or(Work::on(POOL), ("count", n), (job, UsageMessage::Counted(n, None)));
    }
}
