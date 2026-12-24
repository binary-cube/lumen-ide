//! A console's profiling, on its pool.

use super::*;
use kernel::sync::Locked;

impl Inner {
    /// A profile kept (bounded) and shown: its tab (an unpinned plan's replaced before),
    /// its summary line in the Output — the problems counted, a link to the tab, where they
    /// are said (39h4: no longer a line each here). Its tab's id.
    pub(super) fn keep_profile(&self, shown: ProfileShown, plan: Vec<PlanNode>) -> ServiceId {
        let report = Arc::clone(&shown.report);
        {
            let (keep, bytes) = crate::settings::profile_limits();
            let mut stored = crate::profile::StoredProfile::new(
                Arc::clone(&report),
                shown.statement.clone(),
                shown.range.clone(),
            );
            stored.facts.clone_from(&shown.facts);
            stored.fingerprint = shown.fingerprint;
            stored.at = self.runtime.clock();
            stored.elapsed = shown.elapsed;
            stored.stats_asked =
                shown.facts.as_ref().is_some_and(|f| f.tables.iter().any(|t| t.stats.is_some()));
            self.profiles().push(stored, keep, bytes);
        }
        let mut set = PlanSet::new((shown.title, shown.statement), (shown.range, plan));
        set.analyze = shown.analyze;
        set.rolled_back = shown.rolled_back;
        set.elapsed = shown.elapsed;
        set.profile = Some(report.profile.id);
        set.document_hash = shown.document_hash;
        set.table = shown.table;
        set.report = Some(Arc::clone(&report));
        set.facts = shown.facts;
        let id = set.id;
        self.log.push(
            self.line(LogKind::Info, profile_summary(&report))
                .with_link(ViewerAction::OpenLink(id.link())),
        );
        let mut results = self.results();
        results.plans.push(set);
        results.generation += 1;
        id
    }

    /// Profile `id`'s tables' statistics read on the console's connection (when the
    /// auxiliary queries are allowed, the driver has them and isn't limited), kept with its
    /// facts — the stored profile's and its tabs' —, its views told.
    pub(super) fn read_table_stats(self: &Arc<Self>, id: ProfileId) {
        let facts = self.profiles().get(id).and_then(|p| p.facts.clone());
        let tables: Vec<TableRef> = facts
            .as_ref()
            .map(|f| f.tables.iter().map(|t| t.table.clone()).collect())
            .unwrap_or_default();
        if tables.is_empty() || !crate::settings::profile_options(false).statement_history {
            self.done();
            return;
        }
        let cancel = self.cancel.locked().clone();
        let mut session = match self.reuse() {
            Ok(session) => session,
            Err(e) => {
                tracing::debug!(error = %e, "a profile's tables' statistics weren't read");
                self.done();
                return;
            }
        };
        let caps = session.console();
        let allowed = caps.is_some_and(|c| !c.limited && c.profile.table_stats);
        let read = if allowed { session.table_stats(&tables, &cancel) } else { Ok(Vec::new()) };
        self.put_back(session);
        match read {
            Ok(stats) if !stats.is_empty() => {
                let mut merged = facts.as_deref().cloned().unwrap_or_default();
                for t in &mut merged.tables {
                    if let Some(s) = stats
                        .iter()
                        .find(|s| database::profile::rules::same_table(&s.table, &t.table))
                    {
                        t.stats = Some(s.clone());
                    }
                }
                let merged = Arc::new(merged);
                {
                    let mut profiles = self.profiles();
                    if let Some(p) = profiles.get_mut(id) {
                        p.facts = Some(Arc::clone(&merged));
                        // What's shown of it changed: published again.
                        profiles.generation += 1;
                    }
                }
                let mut results = self.results();
                for plan in &mut results.plans {
                    if plan.profile == Some(id) {
                        plan.facts = Some(Arc::clone(&merged));
                        plan.generation += 1;
                    }
                }
            }
            Ok(_) => {}
            Err(e) => tracing::debug!(error = %e, "a profile's tables' statistics weren't read"),
        }
        self.changed();
        self.done();
    }

    /// A profile that failed: its statement marked, the error logged (at its place, with its
    /// link and diagnosis).
    fn profile_failed(
        &self,
        e: &DbError,
        (document, statement): (&str, &PlannedStatement),
    ) -> LastRun {
        self.mark(statement, MarkState::Failed);
        let why = self.log_failure(e, (document, statement), false);
        failed(why, 1)
    }

    /// A profile analyzed (39h3): what the rules need read on the same connection, the
    /// findings against the recent runs; its fingerprint (`rules_flavor`: the session's
    /// dialect).
    fn analyzed(
        &self,
        (session, cancel): (&mut dyn database::Session, &Cancel),
        (mut profile, statement, rules_flavor): (
            database::profile::Profile,
            &PlannedStatement,
            sql::Flavor,
        ),
        options: &ProfileOptions,
    ) -> (Arc<database::profile::derive::ProfileReport>, database::profile::rules::Facts, u64) {
        let sent = statement.sent();
        profile.sum_io();
        // The analysis (39h3): what it needs read on the same connection, the rules.
        let (analysis, recent) = {
            let state = self.state();
            (state.analysis.clone(), state.recent.clone())
        };
        let facts = crate::profile::analysis::gather(
            (session, cancel),
            (&profile, sent, rules_flavor),
            (options.statement_history, analysis.notes.clone()),
        );
        let fingerprint = sql::fingerprint(sent, rules_flavor).hash;
        let report = database::profile::derive(profile);
        let findings = crate::profile::analysis::analyze(
            (&report, &facts),
            (statement, rules_flavor),
            (&recent, analysis.production),
        );
        let report = crate::profile::analysis::with_findings(report, findings);
        (report, facts, fingerprint)
    }

    /// The profile's connection, made or reused; one that can't be had is logged as the run's
    /// failure (and the work ends).
    fn profile_session(
        self: &Arc<Self>,
        connector: &Connector,
        source_name: &str,
    ) -> Option<Box<dyn database::Session>> {
        match self.session(connector, source_name) {
            Ok(session) => Some(session),
            Err(e) => {
                let why = message(&e);
                self.log.push(self.line(LogKind::Error, why.clone()));
                self.state().snapshot.last = Some(failed(why, 1));
                self.done();
                None
            }
        }
    }

    pub(super) fn profile(
        self: &Arc<Self>,
        (statement, options): (&PlannedStatement, &ProfileOptions),
        (connector, source_name): (&Connector, &str),
        (flavor, document): (sql::Flavor, &str),
    ) {
        let cancel = self.cancel.locked().clone();
        let Some(mut session) = self.profile_session(connector, source_name) else { return };
        self.mark(statement, MarkState::Running);
        self.changed();
        let prefix = prefix(&self.state().snapshot.place);
        let analyze = options.depth.runs();
        let words = if analyze { "EXPLAIN ANALYZE" } else { "EXPLAIN" };
        let sent = statement.sent();
        let masked = sql::mask_secrets(sent, flavor).into_owned();
        self.log.push(
            self.line(LogKind::Statement, format!("{words} {masked}"))
                .with_prefix(prefix)
                .as_code("sql"),
        );
        self.results().cursors_closed();
        // Timed from the request (the connection, made or reused, isn't the profile's).
        let asked = self.runtime.now();
        let result = session.profile(sent, options, &cancel);
        let elapsed = self.runtime.now().saturating_duration_since(asked);
        let (last, shown) = match result {
            Ok(mut profile) => {
                self.mark(statement, MarkState::Done);
                // The runner's clock: the whole profile, the network included.
                profile.statement.wall_ms = Some(elapsed.as_secs_f64() * 1000.0);
                // The snapshots': what the engine measured, the same every run.
                #[cfg(any(test, feature = "snapshot"))]
                if self.runtime.is_frozen() {
                    crate::profile::sample::freeze_times(&mut profile);
                }
                let rules_flavor = session.dialect().map_or(flavor, |d| d.flavor());
                let (report, facts, fingerprint) = self.analyzed(
                    (&mut *session, &cancel),
                    (profile, statement, rules_flavor),
                    options,
                );
                let plan = report.profile.plan_nodes();
                let mut steps = 0;
                for node in &plan {
                    steps += write_plan((&self.log, &self.runtime), (node, 0), flavor);
                }
                let rolled_back = report.profile.has_note(ProfileNote::RolledBack);
                let shown = ProfileShown {
                    title: profile_title(sent, flavor),
                    table: profile_table(sent, flavor),
                    report,
                    statement: masked,
                    range: statement.range.clone(),
                    analyze,
                    rolled_back: rolled_back || (analyze && statement.writes()),
                    elapsed,
                    document_hash: document
                        .get(statement.range.clone())
                        .map(ui_components::editor_toolbar::text_hash),
                    facts: Some(Arc::new(facts)),
                    fingerprint,
                };
                let id = self.keep_profile(shown, plan);
                (profiled(elapsed, steps), Some(id))
            }
            Err(DbError::Cancelled) => {
                self.mark(statement, MarkState::Failed);
                self.log.push(self.line(LogKind::Warning, i18n::t("console.cancelled")));
                let mut last = failed(i18n::t("console.cancelled"), 1);
                last.cancelled = true;
                (last, None)
            }
            Err(e) => (self.profile_failed(&e, (document, statement)), None),
        };
        let mut state = self.state();
        state.snapshot.last = Some(last);
        state.reveal = Some(shown);
        drop(state);
        self.put_back(session);
        self.done();
    }
}

/// A profile's run, done: one statement, its plan's steps written to the log.
fn profiled(elapsed: std::time::Duration, steps: usize) -> LastRun {
    LastRun {
        ok: true,
        done: 1,
        total: 1,
        rows: None,
        truncated: false,
        affected: None,
        elapsed,
        error: None,
        cancelled: false,
        plan_steps: Some(steps),
    }
}
