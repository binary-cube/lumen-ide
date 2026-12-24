//! A chart pane's work as a model (the component rule): the chart prepared from the rows
//! for the settings asked (the newest asking wins: an older one not begun never runs, one
//! begun is let go), and an export written where the user chose.
//!
//! Both are its effects, on `chart-prepare`. A preparing that falls says the chart isn't
//! ready; a save runs to its end, the pane closed or not, and one that falls is said as
//! failed.

use std::path::PathBuf;
use std::sync::Arc;

use charts_model::{ChartSpec, Prepared, Unready};
use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};
use ui_components::result_pane::Lent;

/// The pool the charts are prepared and saved on.
const POOL: &str = "chart-prepare";

/// What a preparing made, for which asking.
pub type Made = (u64, Result<Prepared, Unready>);

/// The model's state.
pub struct ChartWork {
    files: Arc<dyn data_tables::files::ChartFiles>,
    asked: Option<(ChartSpec, Lent)>,
    /// The askings counted (the newest one's answer kept); one being prepared.
    pub askings: u64,
    pub preparing: bool,
    /// What was prepared last (taken once).
    pub made: Tracked<Option<Handoff<Made>>>,
    /// A save asked, one going, how the last went (taken once).
    save: Option<(PathBuf, String)>,
    pub saving: bool,
    saves: u64,
    pub saved: Tracked<Option<Handoff<Result<String, String>>>>,
    asks: Tracked<u64>,
}

impl std::fmt::Debug for ChartWork {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChartWork").field("askings", &self.askings).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum ChartMessage {
    /// The chart prepared from `rows` for `spec`.
    Prepare(Box<(ChartSpec, Lent)>),
    Prepared(u64, Result<Prepared, Unready>),
    /// The chart's SVG saved as `path` (an `.svg` as SVG, anything else as PNG).
    Save(PathBuf, String),
    Saved(Result<String, String>),
}

impl ChartWork {
    /// A pane's work, saving through `files`.
    pub fn new(files: Arc<dyn data_tables::files::ChartFiles>) -> Self {
        Self {
            files,
            asked: None,
            askings: 0,
            preparing: false,
            made: Tracked::default(),
            save: None,
            saving: false,
            saves: 0,
            saved: Tracked::default(),
            asks: Tracked::default(),
        }
    }
}

impl Model for ChartWork {
    type Message = ChartMessage;
    const NAME: &'static str = "chart-pane";

    fn apply(&mut self, message: ChartMessage, write: &mut Write) {
        match message {
            ChartMessage::Prepare(asked) => {
                self.askings += 1;
                self.asked = Some(*asked);
                self.preparing = true;
                self.asks.update(write, |n| *n += 1);
            }
            ChartMessage::Prepared(n, made) => {
                if n == self.askings {
                    self.preparing = false;
                    self.made.set(write, Some(Handoff::new((n, made))));
                }
            }
            ChartMessage::Save(path, svg) => {
                self.save = Some((path, svg));
                self.asks.update(write, |n| *n += 1);
            }
            ChartMessage::Saved(saved) => {
                self.saving = false;
                self.saved.set(write, Some(Handoff::new(saved)));
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ChartMessage>) {
        if let Some((spec, rows)) = self.asked.take() {
            let n = self.askings;
            let job = move || ChartMessage::Prepared(n, charts_model::prepare(&spec, &*rows));
            let gave = ChartMessage::Prepared(n, Err(Unready::NotConfigured));
            run.start_or(Work::on(POOL), ("prepare", n), (job, gave));
        }
        if !self.saving
            && let Some((path, svg)) = self.save.take()
        {
            self.saving = true;
            self.saves += 1;
            let files = Arc::clone(&self.files);
            let job =
                move || ChartMessage::Saved(files.save(&path, &svg).map_err(|why| why.to_string()));
            let gave = ChartMessage::Saved(Err(i18n::t("charts.save_stopped")));
            // A write: it runs to its end, the pane closed or not.
            run.start_kept_or(Work::on(POOL), ("save", self.saves), (job, gave));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/chart_work.rs"]
mod tests;
