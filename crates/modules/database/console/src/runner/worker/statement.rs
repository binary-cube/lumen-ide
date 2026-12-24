//! One statement of a run, after it ran: the transaction followed, what it brought logged
//! and marked, what it did to the schema; and the run that couldn't have its session.

use super::*;

impl Inner {
    /// The run's session couldn't be had: why logged, its first statement marked failed (in
    /// the editor), the run ended with nothing brought.
    pub(super) fn session_failed(
        self: &Arc<Self>,
        request: &RunRequest,
        (e, mut last): (&DbError, LastRun),
    ) {
        let why = message(e);
        self.log.push(self.line(LogKind::Error, why.clone()));
        if let Some(first) = request.statements.first()
            && !request.detached
        {
            self.mark(first, MarkState::Failed);
        }
        last.ok = false;
        last.error = Some(why);
        let mut state = self.state();
        state.snapshot.last = Some(last);
        state.reveal = Some(None);
        drop(state);
        self.done();
    }

    /// The transaction followed after `statement` ran (`ok`: it did): what ran, then the
    /// engine's word; a write kept in the transaction's statements (at most [`HISTORY`]).
    pub(super) fn follow_tx(
        self: &Arc<Self>,
        (statement, ok, masked): (&PlannedStatement, bool, &str),
        (request, session, flavor): (&RunRequest, &dyn database::Session, sql::Flavor),
    ) {
        let (tx, index) = {
            let mut state = self.state();
            let index = state.executed;
            state.executed += 1;
            let tx = state.snapshot.tx.on_statement(
                index,
                (statement.kind, ok),
                (request.settings.tx, session.dialect().map_or(flavor, |d| d.flavor())),
            );
            (tx, index)
        };
        let tx = tx.follow(index, session.in_transaction());
        self.set_tx(tx);
        if tx.is_open() && statement.writes() && ok {
            let mut state = self.state();
            state.tx_statements.push(masked.to_owned());
            let excess = state.tx_statements.len().saturating_sub(HISTORY);
            state.tx_statements.drain(..excess);
        }
    }

    /// A statement that ran: its notices, its sets ended, its mark, what it made or attached,
    /// its line in the Output, the tables it changed. `true`: the run stops (it was cancelled).
    pub(super) fn statement_ran(
        self: &Arc<Self>,
        outcome: &database::RunOutcome,
        ran: Ran<'_>,
    ) -> bool {
        let Ran {
            request,
            statement: (i, statement, sent, tokens),
            sets,
            session,
            cancel,
            flavor,
            last,
            counts,
        } = ran;
        let (sets, rerunnable, (execution, fetching, total_time)) = sets;
        let (ddl, shown) = counts;
        for notice in &outcome.notices {
            let text = match &notice.detail {
                Some(detail) => {
                    format!("{}: {} ({detail})", notice.severity, notice.message)
                }
                None => format!("{}: {}", notice.severity, notice.message),
            };
            self.log.push(self.line(LogKind::Notice, text));
        }
        let cancelled = outcome.stopped && cancel.is_cancelled();
        self.finish_sets(sets, (execution, fetching), |last_set| {
            if !last_set {
                More::None
            } else if let Some(token) = outcome.more.clone() {
                More::Cursor(token)
            } else if outcome.truncated {
                if rerunnable { More::Rerun } else { More::Lost }
            } else {
                More::None
            }
        });
        if let Some(id) = sets.last() {
            *shown = Some(*id);
        }
        self.mark_unless(
            request,
            statement,
            if cancelled { MarkState::Failed } else { MarkState::Done },
        );
        last.done = i + 1;
        last.affected = outcome.affected;
        last.truncated = outcome.truncated;
        last.rows = (!sets.is_empty()).then_some(outcome.rows);
        if self.schema_touched(statement, flavor) {
            *ddl += 1;
        }
        let text = if cancelled {
            last.cancelled = true;
            i18n::t("console.cancelled")
        } else if !sets.is_empty() {
            i18n::tr!(
                "console.rows_retrieved",
                count = outcome.rows,
                from = 1,
                total = millis(total_time),
                exec = millis(execution),
                fetch = millis(fetching)
            )
        } else if let Some(n) = outcome.affected {
            i18n::tr!("console.rows_affected", count = n, total = millis(total_time))
        } else {
            i18n::tr!("console.completed", total = millis(total_time))
        };
        self.log.push(self.line(LogKind::Result, text));
        if outcome.truncated && sets.last().is_some() && !rerunnable && outcome.more.is_none() {
            self.log.push(self.line(LogKind::Warning, i18n::t("console.rows_left")));
        }
        if statement.writes() && !cancelled {
            self.changed_tables((sent, tokens), flavor, session);
        }
        cancelled
    }

    /// What `statement` did to the schema: the tables it made kept (a temporary table the
    /// schema's own connection won't see is never an unknown one here), an `ATTACH` noted.
    /// `true` when it touches the schema.
    fn schema_touched(self: &Arc<Self>, statement: &PlannedStatement, flavor: sql::Flavor) -> bool {
        let touched = statement.kind.touches_schema();
        if touched {
            // What it made (a temporary table the schema's own connection won't
            // see): never an unknown table in this console.
            let made =
                sql::created_tables(&statement.text, &sql::lex(&statement.text, flavor), flavor);
            if !made.is_empty() {
                let mut state = self.state();
                for t in made {
                    if !state.created.contains(&t) {
                        state.created.push(t);
                    }
                }
            }
        }
        if statement.text.trim_start().get(..6).is_some_and(|w| w.eq_ignore_ascii_case("ATTACH")) {
            self.state().attached = true;
        }
        touched
    }
}

/// What a statement that ran brings to [`Inner::statement_ran`]: the run, the statement (its
/// place in the run, what was sent, its tokens), its sets (whether it can run again, its
/// times: execution, fetching, total), the session, the run's cancel, the dialect, and what the
/// run adds up (its last result, the schema changes, the result to show).
pub(super) struct Ran<'a> {
    pub(super) request: &'a RunRequest,
    pub(super) statement: (usize, &'a PlannedStatement, &'a str, &'a [sql::Token]),
    pub(super) sets: (&'a [ServiceId], bool, (Duration, Duration, Duration)),
    pub(super) session: &'a dyn database::Session,
    pub(super) cancel: &'a Cancel,
    pub(super) flavor: sql::Flavor,
    pub(super) last: &'a mut LastRun,
    pub(super) counts: (&'a mut usize, &'a mut Option<ServiceId>),
}

/// A statement run: what it gave, the sets it brought (and whether they can be run again),
/// its tokens, its times (execution, fetching, all).
pub(super) struct Executed {
    pub(super) result: Result<database::RunOutcome, DbError>,
    pub(super) sets: Vec<ServiceId>,
    pub(super) rerunnable: bool,
    pub(super) tokens: Vec<sql::Token>,
    pub(super) times: (Duration, Duration, Duration),
}

impl Inner {
    /// One statement run (`keep_cursor`: the last query of the run keeps its cursor), its sets
    /// collected as they come, the transaction followed (what ran, then the engine's word).
    /// Whatever a cursor kept is read by running its query again from now.
    pub(super) fn execute(
        self: &Arc<Self>,
        request: &RunRequest,
        (statement, masked): (&PlannedStatement, &str),
        (session, cancel, keep_cursor): (&mut dyn database::Session, &Cancel, bool),
    ) -> Executed {
        let flavor = request.settings.flavor;
        let sent = statement.sent();
        self.results().cursors_closed();
        let at = self.runtime.now();
        let tokens = sql::lex(sent, flavor);
        let mut sink = Collecting::new(self, Destination::New, (masked, statement.range.clone()));
        sink.title = self.title_of(sent, flavor);
        sink.rerunnable = sql::rerunnable(sent, &tokens, flavor);
        sink.shape = Some(sql::query_shape(sent, &tokens, flavor));
        let options = RunOptions { fetch_limit: request.settings.fetch_limit, keep_cursor };
        let result = session.run((sent, &options), (&mut sink, cancel));
        self.follow_tx((statement, result.is_ok(), masked), (request, &*session, flavor));
        let end = self.runtime.now();
        let total_time = end.saturating_duration_since(at);
        let execution = sink.first.map_or(total_time, |f| f.saturating_duration_since(at));
        let fetching = total_time.saturating_sub(execution);
        sink.flush();
        let (sets, rerunnable) = (std::mem::take(&mut sink.sets), sink.rerunnable);
        drop(sink);
        Executed { result, sets, rerunnable, tokens, times: (execution, fetching, total_time) }
    }
}

/// A statement that failed, with what it's told against: its run, its place in it, the sets
/// it brought before failing.
pub(super) struct Failed<'a> {
    pub(super) request: &'a RunRequest,
    pub(super) statement: (usize, &'a PlannedStatement),
    pub(super) sets: &'a [ServiceId],
}

impl Inner {
    /// A statement that failed or was stopped: its sets ended, it marked failed, a stop said,
    /// an error logged (at its place, with its link) and kept as the run's. `true`: the run
    /// stops here (a stop; an error when the run stops on errors, or it was the only one).
    pub(super) fn statement_failed(
        self: &Arc<Self>,
        e: &DbError,
        Failed { request, statement: (i, statement), sets }: Failed<'_>,
        ((execution, fetching), last): ((Duration, Duration), &mut LastRun),
    ) -> bool {
        self.finish_sets(sets, (execution, fetching), |_| More::None);
        self.mark_unless(request, statement, MarkState::Failed);
        if matches!(e, DbError::Cancelled) {
            self.log.push(self.line(LogKind::Warning, i18n::t("console.cancelled")));
            last.cancelled = true;
            return true;
        }
        let why = self.log_failure(e, (&request.document, statement), request.detached);
        last.ok = false;
        last.error = Some(why);
        last.done = i;
        request.settings.stop_on_error || request.statements.len() == 1
    }
}

impl LastRun {
    /// A run of `total` statements, starting: nothing done yet.
    pub(super) fn starting(total: usize) -> Self {
        LastRun {
            ok: true,
            done: 0,
            total,
            rows: None,
            truncated: false,
            affected: None,
            elapsed: Duration::ZERO,
            error: None,
            cancelled: false,
            plan_steps: None,
        }
    }
}
