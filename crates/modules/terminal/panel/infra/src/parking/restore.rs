//! A parked terminal's rows brought back to memory: now or while it's moving.

use super::*;

impl<L: EventListener> Parking<L> {
    /// Whether it must be put back before what's drawn is read (parked scrolled back).
    pub(crate) fn must_restore(&self) -> bool {
        self.parked.load(Ordering::Acquire) && self.scrolled.load(Ordering::Acquire)
    }

    /// The parked rows put back into the grid now (`wait`: whatever it takes; else `false`
    /// when the emulator or a park is busy). Rows parked before an erase are let go; while a
    /// full-screen program has its own screen they stay parked.
    pub(crate) fn restore(&self, wait: bool) -> bool {
        self.restore_with(wait, wait)
    }

    /// The rows in memory put back now, from the UI thread (a resize, a scroll): never a
    /// file read there — what's out of memory comes back on a worker, after (it's older:
    /// above what's put back now). `false` when it had to wait.
    pub(crate) fn restore_now(self: &Arc<Self>) -> bool
    where
        L: Send + 'static,
    {
        let done = self.restore_with(true, false);
        let left = {
            let store = lock(&self.store);
            !store.spilled.is_empty() || store.moving > 0
        };
        if left && !self.restoring.swap(true, Ordering::AcqRel) {
            let me = Arc::clone(self);
            kernel::work::run("terminal-park", move || {
                me.restore(true);
                me.restoring.store(false, Ordering::Release);
                (me.restored)();
            });
        }
        done
    }

    /// Waits (a worker: told when some land, at most [`MOVING_WAIT`]) for rows on their way
    /// out to land. `false` if they didn't.
    pub(super) fn moving_done(&self) -> bool {
        let until = Instant::now() + MOVING_WAIT;
        let mut store = lock(&self.store);
        while store.moving > 0 {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            store = match self.landed.wait_timeout(store, left) {
                Ok((store, _)) => store,
                Err(poisoned) => poisoned.into_inner().0,
            };
        }
        true
    }

    /// The parked rows' store, waited for (`wait`) or only if it's free now (`None`: busy).
    fn store_now(&self, wait: bool) -> Option<std::sync::MutexGuard<'_, Store>> {
        if wait {
            return Some(lock(&self.store));
        }
        match self.store.try_lock() {
            Ok(store) => Some(store),
            Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// [`Self::restore`]; `read`: the rows out of memory read back first (a worker's only).
    pub(super) fn restore_with(&self, wait: bool, read: bool) -> bool {
        self.used.store(now_ms(), Ordering::Relaxed);
        if !self.parked.load(Ordering::Acquire) {
            return true;
        }
        let Some(term) = self.term.upgrade() else { return true };
        // Out of memory: read back first, once what's on its way out has landed (else it
        // would come back after older rows: out of order).
        if read
            && self.moving_done()
            && self.erased.load(Ordering::Acquire) == lock(&self.store).erased
        {
            self.read_spilled();
        }
        let Some(mut store) = self.store_now(wait) else { return false };
        if store.erased != self.erased.load(Ordering::Acquire) {
            store.parked = Parked::default();
            self.let_go_spilled(&mut store);
        }
        if !store.holds() {
            store.scrolled = 0;
            self.counted(&store);
            self.release(store);
            return true;
        }
        // Out of memory: read back on a worker (a frame never reads a file). Written out
        // meanwhile (with a wait): the rest comes back now, those at the next draw.
        if !store.spilled.is_empty() && !wait {
            return false;
        }
        // Rows on their way (written out or read back): newer or older than these — none put
        // back until they've landed.
        if store.moving > 0 {
            return false;
        }
        // A look first: nothing unpacked for a full-screen program's screen, nor more
        // than the history's limit leaves room for.
        {
            let term = if wait {
                term.lock_unfair()
            } else {
                match term.try_lock_unfair() {
                    Some(term) => term,
                    None => return false,
                }
            };
            if term.mode().contains(TermMode::ALT_SCREEN) {
                return true;
            }
            let room =
                self.limit.load(Ordering::Relaxed).saturating_sub(term.grid().history_size());
            store.parked.keep(room);
        }
        // Unpacked outside the emulator's lock (its reader goes on).
        let runs = store.parked.take();
        let mut term = term.lock_unfair();
        if store.erased != self.erased.load(Ordering::Acquire) {
            // Erased meanwhile: those rows are gone.
        } else if term.mode().contains(TermMode::ALT_SCREEN) {
            // Its own screen meanwhile: parked again as they were.
            for (columns, rows) in &runs {
                store.parked.push(rows, *columns);
            }
            self.counted(&store);
            return true;
        } else {
            let columns = term.columns();
            let rows: Vec<Row<Cell>> =
                runs.into_iter().flat_map(|(width, rows)| reflow(rows, width, columns)).collect();
            let limit = self.limit.load(Ordering::Relaxed);
            put_back((term.grid_mut(), rows), (limit, store.scrolled));
        }
        store.scrolled = 0;
        // Counted with the grid still locked: a frame sees the history's length whole.
        self.counted(&store);
        drop(term);
        self.release(store);
        true
    }
}
