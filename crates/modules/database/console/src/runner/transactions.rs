//! The console's transaction: its statements, acknowledged or refused, finished; when it's idle or too long, and the user told.

use super::*;

impl Runner {
    /// Where its transaction is.
    pub fn tx(&self) -> TxState {
        self.inner.state().snapshot.tx
    }

    /// The statements that may have written in the open transaction (what Commit makes
    /// permanent), oldest first.
    pub fn transaction_statements(&self) -> Vec<String> {
        self.inner.state().tx_statements.clone()
    }

    /// The user confirmed `what` already in this console's session (asked once).
    pub fn acknowledged(&self, what: &str) -> bool {
        self.inner.state().acknowledged.contains(&what)
    }

    /// `what` confirmed: not asked again while the project is open.
    pub fn acknowledge(&self, what: &'static str) {
        let mut state = self.inner.state();
        if !state.acknowledged.contains(&what) {
            state.acknowledged.push(what);
        }
    }

    /// A statement refused before it was sent (a read-only source's write): why, in the
    /// Output.
    pub fn refused(&self, why: String) {
        self.inner.log.push(self.inner.line(LogKind::Warning, why));
        self.inner.state().reveal = Some(None);
        self.inner.changed();
    }

    /// Commits (`true`) or rolls back the transaction open.
    pub fn finish_transaction(&self, commit: bool) -> bool {
        if !self.inner.state().snapshot.in_transaction || !self.start() {
            return false;
        }
        self.inner.changed();
        let inner = Arc::clone(&self.inner);
        self.inner.runtime.spawn(move || inner.finish_transaction(commit));
        true
    }

    /// Unused for its idle time at `now` (connected, nothing running, no transaction open).
    /// A transaction or a cursor open, it never is.
    pub fn idle_at(&self, now: Instant) -> bool {
        let cursor = self.inner.results().has_cursor();
        let state = self.inner.state();
        let s = &state.snapshot;
        state.idle.is_some_and(|idle| {
            s.connected
                && !s.busy
                && !s.tx.is_open()
                && !cursor
                && now.saturating_duration_since(state.last_used) >= idle
        })
    }

    /// When it will be idle (`None`: not connected, a transaction or a cursor open, or
    /// never closed for that).
    pub fn idle_due(&self) -> Option<Instant> {
        let cursor = self.inner.results().has_cursor();
        let state = self.inner.state();
        let s = &state.snapshot;
        (s.connected && !s.busy && !s.tx.is_open() && !cursor)
            .then_some(())
            .and(state.idle)
            .map(|i| state.last_used + i)
    }

    /// When its open transaction gets old enough to be told (`None`: none open, or told).
    pub fn long_due(&self) -> Option<Instant> {
        let state = self.inner.state();
        (!state.long_told).then_some(())?;
        state
            .snapshot
            .tx_since
            .filter(|_| state.snapshot.tx.is_open())
            .map(|t| t + LONG_TRANSACTION)
    }

    /// Its transaction is open for [`LONG_TRANSACTION`] at `now`: told once (it may hold
    /// locks). `true` if it was told now.
    pub fn tell_long_transaction(&self, now: Instant) -> bool {
        if self.long_due().is_none_or(|due| now < due) {
            return false;
        }
        let context = {
            let mut state = self.inner.state();
            state.long_told = true;
            state.context.clone()
        };
        context.notifier.show(
            Notification::warning(i18n::tr!(
                "console.long_transaction",
                name = context.name.as_str()
            ))
            .with_detail(i18n::t("console.long_transaction_detail")),
        );
        true
    }
}
