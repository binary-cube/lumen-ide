//! A result's export as a model (the component rule): the one going (and how to stop it),
//! and how the last one ended.
//!
//! The export is its effect, on the console's runtime, given whole by the view: the rows
//! here written in the order and filter shown, or the query run again by the runner (the
//! rest isn't here). One at a time; it runs to its end, the view closed or not. Stopped, it
//! ends as cancelled; one that falls ends as failed.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use database::Cancel;
use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};
use ui_components::data_grid::export::ExportOutcome;

/// The pool exports run on (the console's runtime places it).
const POOL: &str = "db-console";

/// An export to run: it writes until `cancel` says stop, counting its rows, then says how
/// it ended.
pub type ExportJob = Box<dyn FnOnce(&Cancel, &AtomicU64) -> ExportOutcome + Send>;

/// The rows an export wrote so far: counted by its job as it goes, read by the bar.
// shared with workers: a counter the job adds to and the paint reads (no lock, no state).
pub type Rows = Arc<AtomicU64>;

/// The model's state.
#[derive(Default)]
pub struct ResultExport {
    asked: Option<ExportJob>,
    /// The export going: how to stop it, its rows written so far.
    pub going: Option<(Cancel, Rows)>,
    exports: u64,
    /// How the last one ended (taken once).
    pub ended: Tracked<Option<Handoff<ExportOutcome>>>,
}

impl std::fmt::Debug for ResultExport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResultExport").field("going", &self.going.is_some()).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum ExportMessage {
    /// `job` run (unless one goes).
    Start(ExportJob),
    /// The one going stopped.
    Stop,
    /// Export `n` ended.
    Ended(u64, ExportOutcome),
}

impl Model for ResultExport {
    type Message = ExportMessage;
    const NAME: &'static str = "db-console-export";

    fn apply(&mut self, message: ExportMessage, write: &mut Write) {
        match message {
            ExportMessage::Start(job) => {
                if self.going.is_some() {
                    return;
                }
                self.going = Some((Cancel::default(), Rows::default()));
                self.asked = Some(job);
                self.exports += 1;
                self.ended.set(write, None);
            }
            ExportMessage::Stop => {
                if let Some((cancel, _)) = &self.going {
                    cancel.cancel();
                }
            }
            ExportMessage::Ended(n, outcome) => {
                if n == self.exports {
                    self.going = None;
                    self.ended.set(write, Some(Handoff::new(outcome)));
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ExportMessage>) {
        let (Some(job), Some((cancel, rows))) = (self.asked.take(), self.going.clone()) else {
            return;
        };
        let n = self.exports;
        let gave =
            ExportMessage::Ended(n, ExportOutcome::Failed(i18n::t("console.export_stopped")));
        // A write: it runs to its end, the view closed or not.
        run.start_kept_or(
            Work::on(POOL),
            ("export", n),
            (move || ExportMessage::Ended(n, job(&cancel, &rows)), gave),
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/result_export.rs"]
mod tests;
