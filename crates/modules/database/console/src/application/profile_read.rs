//! What a profile's view reads and waits on (the component rule): the plan it shows (its
//! console's tab's, or the one an editor tab was given), the rules ignored and the findings
//! shown, what's known of its tables (their statistics asked once), and its JSON export.
//!
//! It reads the console's published state only (`Runner::with_shown`, never the engine's
//! locks), when the tab's or the bar's state moved (`Look`). The export is its effect, on
//! the console's pool, run to its end (the view closed or not) and told once.

use std::path::PathBuf;
use std::sync::Arc;

use database::profile::ProfileReport;
use database::profile::rules::Facts;
use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};

use ui_components::{Level, ServiceId};

use crate::results::PlanSet;
use crate::runner::Runner;

/// The pool the export runs on (the consoles').
const POOL: &str = "db-console";

/// Where a profile's view takes its plan from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProfileSource {
    /// Tab `id` of its console (the Services window's).
    Services(ServiceId),
    /// An editor tab's: given once.
    Tab,
    #[default]
    None,
}

/// The model's state.
#[derive(Default)]
pub struct ProfileRead {
    runner: Option<Runner>,
    source: ProfileSource,
    /// The tab's and the bar's generations last read.
    seen: Option<(Option<u64>, u64, u64)>,
    pub set: Tracked<Option<PlanSet>>,
    ignored: Vec<String>,
    /// The findings shown (those of rules not ignored), by index into the report's; their
    /// generation (moved when the ignored rules did).
    pub shown: Tracked<Vec<usize>>,
    pub shown_generation: u64,
    /// The findings listed only of this severity (`None`: all).
    pub severity: Option<Level>,
    /// What's known of the profile's tables.
    pub facts: Tracked<Option<Arc<Facts>>>,
    /// Its tables' statistics were asked for (once).
    pub stats_asked: bool,
    /// Read again (the view follows: its tree made again).
    pub looked: Tracked<u64>,
    export: Option<(Arc<ProfileReport>, PathBuf)>,
    exports: u64,
    /// How the export went (taken once).
    pub exported: Tracked<Option<Handoff<Result<PathBuf, String>>>>,
    asks: Tracked<u64>,
}

impl std::fmt::Debug for ProfileRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileRead").field("source", &self.source).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum ProfileMessage {
    /// Read from `runner`'s console, from `source` (an editor tab's plan given).
    Attach(Runner, ProfileSource, Option<Box<PlanSet>>),
    /// Read again if the tab's or the bar's state moved.
    Look,
    /// Its tables' statistics read in the background, if they aren't known (once).
    AskStats,
    /// The findings listed only of `severity`, or all again when it's the one chosen.
    Severity(Option<Level>),
    /// The report written to `path` as JSON.
    Export(Arc<ProfileReport>, PathBuf),
    Exported(Result<PathBuf, String>),
}

impl ProfileRead {
    pub fn runner(&self) -> Option<&Runner> {
        self.runner.as_ref()
    }

    pub fn source(&self) -> ProfileSource {
        self.source
    }

    /// The profile shown.
    pub fn report(&self) -> Option<&Arc<ProfileReport>> {
        self.set.get().as_ref()?.report.as_ref()
    }

    fn look(&mut self, write: &mut Write) {
        let Some(runner) = self.runner.clone() else { return };
        let tab = match self.source {
            ProfileSource::Services(id) => runner.with_shown(|s| s.result_generation(id)),
            _ => Some(0),
        };
        let (bar, profiles) =
            runner.with_shown(|s| (s.snapshot.stamp().get(), s.profiles.stamp().get()));
        let key = (tab, bar, profiles);
        if self.seen == Some(key) {
            return;
        }
        let first = self.seen.is_none();
        self.seen = Some(key);
        if let ProfileSource::Services(id) = self.source {
            let set = runner.with_shown(|s| s.plan(id).map(|p| (**p).clone()));
            self.set.set(write, set);
        }
        let ignored = runner.with_shown(|s| s.snapshot.get().ignored.clone());
        if ignored != self.ignored || first {
            self.ignored = ignored;
            self.shown_generation += 1;
        }
        let Some(report) = self.report().cloned() else {
            self.looked.update(write, |n| *n += 1);
            return;
        };
        let id = report.profile.id;
        let facts = runner
            .with_shown(|s| s.profiles.get().facts.get(&id).cloned())
            .or_else(|| self.set.get().as_ref().and_then(|s| s.facts.clone()));
        self.facts.set(write, facts);
        let ignored = &self.ignored;
        let shown = (0..report.findings.len())
            .filter(|&i| !ignored.iter().any(|r| r == report.findings[i].rule))
            .collect();
        self.shown.set(write, shown);
        self.looked.update(write, |n| *n += 1);
    }
}

impl Model for ProfileRead {
    type Message = ProfileMessage;
    const NAME: &'static str = "database-profile-read";

    fn apply(&mut self, message: ProfileMessage, write: &mut Write) {
        match message {
            ProfileMessage::Attach(runner, source, set) => {
                self.runner = Some(runner);
                self.source = source;
                if let Some(set) = set {
                    self.set.set(write, Some(*set));
                }
                self.seen = None;
                self.look(write);
            }
            ProfileMessage::Look => self.look(write),
            ProfileMessage::AskStats => {
                if self.stats_asked {
                    return;
                }
                let known = self
                    .facts
                    .get()
                    .as_ref()
                    .is_some_and(|f| f.tables.iter().any(|t| t.stats.is_some()));
                let (Some(runner), Some(id)) =
                    (self.runner.clone(), self.report().map(|r| r.profile.id))
                else {
                    return;
                };
                self.stats_asked = true;
                if !known {
                    // Asked of the engine (its own queue, its own once).
                    runner.load_table_stats(id);
                }
            }
            ProfileMessage::Severity(level) => {
                self.severity = if self.severity == level { None } else { level };
                self.shown_generation += 1;
                self.looked.update(write, |_| {});
            }
            ProfileMessage::Export(report, path) => {
                self.export = Some((report, path));
                self.asks.update(write, |n| *n += 1);
            }
            ProfileMessage::Exported(result) => {
                self.exported.set(write, Some(Handoff::new(result)))
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ProfileMessage>) {
        let Some((report, path)) = self.export.take() else { return };
        self.exports += 1;
        let job = move || {
            let json = crate::profile::export::json(&report);
            let result = database_console_infra::write(&path, &json)
                .map(|()| path)
                .map_err(|e| e.to_string());
            ProfileMessage::Exported(result)
        };
        let fell = ProfileMessage::Exported(Err(i18n::t("profile.view.export_stopped")));
        // A write: it runs to its end, the view closed or not.
        run.start_kept_or(Work::on(POOL), ("export", self.exports), (job, fell));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/profile_read.rs"]
mod tests;
