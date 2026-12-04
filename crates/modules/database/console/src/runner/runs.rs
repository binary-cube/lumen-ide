//! The statements run: started from the queue, explained, followed, stopped; the connection let go; what the runner holds in memory and lets go.

use super::*;

impl Runner {
    /// Runs `request`'s statements in the background. `false`: something is running (one
    /// thing at a time), or nothing was asked. The unpinned results go (this run's replace
    /// them).
    pub fn run(&self, request: RunRequest) -> bool {
        if request.statements.is_empty() || !self.start() {
            return false;
        }
        {
            let mut state = self.inner.state();
            state.connector = Some(Arc::clone(&request.connector));
            state.source_name = request.source_name.clone();
            state.settings = request.settings.clone();
            let total = request.statements.len();
            state.snapshot.running =
                Some(Progress { index: 0, total, since: self.inner.runtime.now() });
            state.snapshot.marks.clear();
            state.snapshot.marks_generation += 1;
            // What a result's tab asked of its table is kept (the rest is this run's).
            state.queued.retain(|q| matches!(q, Queued::Describe(_) | Queued::Whole(..)));
            let at = self.inner.runtime.now().saturating_duration_since(self.inner.started);
            for s in &request.statements {
                let hash = sql::fingerprint(s.sent(), request.settings.flavor).hash;
                state.recent.record(hash, at);
            }
        }
        let sent: Vec<&str> = request.statements.iter().map(PlannedStatement::sent).collect();
        self.track(&sent, &request.source_name);
        // Replaced by this run's (a cursor of theirs is closed by its first statement).
        self.inner.results().replace_unpinned();
        self.inner.clear_diagnostics();
        self.inner.changed();
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(move || inner.run(&request));
        true
    }

    /// Explains `statement` (its plan; `analyze`: as it runs) in the background: its profile
    /// (as the settings ask: [`crate::settings::profile_options`]) kept, its plan in a Plan
    /// tab of the Services window (an unpinned one replaced), its summary and tree in the
    /// Output. `document` is the console's text it was planned from (an error placed in it).
    pub fn explain(
        &self,
        (statement, analyze): (PlannedStatement, bool),
        (connector, source_name): (Connector, String),
        (flavor, document): (sql::Flavor, Arc<str>),
    ) -> bool {
        let options = crate::settings::profile_options(analyze);
        self.profile((statement, options), (connector, source_name), (flavor, document))
    }

    /// Lists the databases and schemas it can switch to (connecting if it isn't).
    pub fn list_places(&self, connector: Connector, source_name: String) -> bool {
        if !self.start() {
            return false;
        }
        self.inner.changed();
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(move || inner.list_places(&connector, &source_name));
        true
    }

    /// What starts running listed as an operation ([`QUERIES`]): its text, where it runs
    /// (the source, the database, the console), stopped as the console's Stop does.
    pub(super) fn track(&self, statements: &[&str], source: &str) {
        let (project, console, database) = {
            let state = self.inner.state();
            (
                state.context.project,
                state.context.name.clone(),
                state.snapshot.place.database.clone(),
            )
        };
        let (subject, text) = query_texts(statements);
        let id = QUERIES.start(
            (project, workbench_model::ActivityKind::Query),
            (subject, workbench_model::ActivityUnit::Rows, None),
        );
        let detail: Vec<&str> = [Some(source), database.as_deref(), Some(console.as_str())]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect();
        QUERIES.describe(id, detail.join(" · "), Some(text));
        let inner = Arc::downgrade(&self.inner);
        QUERIES.stoppable_with(id, move || {
            if let Some(inner) = inner.upgrade() {
                Runner { inner }.stop();
            }
        });
        self.inner.state().activity = Some(id);
    }

    /// Stops what runs (the engine asked to). `false`: nothing runs.
    pub fn stop(&self) -> bool {
        let state = self.inner.state();
        if state.snapshot.running.is_none() && !state.snapshot.busy {
            return false;
        }
        drop(state);
        self.inner.cancel.locked().cancel();
        true
    }

    /// Closes the connection (another database chosen, idle): in the background, after
    /// what runs is stopped. The next run opens it again.
    pub fn disconnect(&self) {
        self.inner.disconnect();
    }

    /// A transaction left open is given up: the connection closes (the engine rolls it
    /// back), its state forgotten at once (the console may close).
    pub fn abandon(&self) {
        self.inner.state().uncommitted.clear();
        self.inner.set_tx(TxState::Idle);
        self.inner.disconnect();
    }

    /// `queued` now if the runner is free, else once it is.
    pub(super) fn queue(&self, queued: Queued) -> bool {
        if !self.start() {
            let mut state = self.inner.state();
            if !state.queued.contains(&queued) {
                state.queued.push_back(queued);
            }
            drop(state);
            self.inner.changed();
            return true;
        }
        self.inner.changed();
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(move || inner.run_queued(queued));
        true
    }

    /// Marks it busy, if it wasn't.
    pub(super) fn start(&self) -> bool {
        let mut state = self.inner.state();
        if state.snapshot.busy {
            return false;
        }
        state.snapshot.busy = true;
        *self.inner.cancel.locked() = Cancel::default();
        true
    }

    /// What it holds: the Output's lines, the results' rows, the profiles.
    pub fn memory(&self) -> usize {
        let results = self.inner.results();
        self.inner.log.memory()
            + results.bytes()
            + results.plan_bytes()
            + self.inner.profiles().bytes()
    }

    /// Clears what can be made again (the Output's lines, the switcher's lists, the rows of
    /// the results that can be read again, the unpinned profiles).
    pub fn purge(&self) {
        self.inner.log.clear();
        self.inner.profiles().purge();
        self.inner.state().snapshot.places = None;
        {
            let mut results = self.inner.results();
            for set in &mut results.sets {
                if set.rerunnable && !set.loading {
                    set.rows.clear();
                    set.dropped = true;
                    set.touch();
                }
            }
        }
        self.inner.changed();
    }

    /// The tables its statements made, and whether it attached another database.
    pub fn made(&self) -> (Vec<TableRef>, bool) {
        let state = self.inner.state();
        (state.created.clone(), state.attached)
    }

    /// The error underlined in the text is let go (its statement was edited).
    pub fn clear_diagnostics(&self) {
        self.inner.clear_diagnostics();
        self.inner.changed();
    }
}
