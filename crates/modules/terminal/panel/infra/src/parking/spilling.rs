//! A terminal's rows spilled to the disk when they're many, read back, trimmed, let go.

use super::*;

impl<L: EventListener> Parking<L> {
    /// Where its parked rows go out of memory (the first store given is kept).
    pub(crate) fn set_spill(&self, store: Arc<dyn SpillStore>) {
        let _ = self.spill.set(store);
    }

    /// Its rows out of memory let go unread (on a worker: deleting a file), and those on
    /// their way when they arrive.
    pub(super) fn let_go_spilled(&self, store: &mut Store) {
        store.generation = store.generation.wrapping_add(1);
        store.moving = 0;
        store.moving_skip = 0;
        self.landed.notify_all();
        let spilled = std::mem::take(&mut store.spilled);
        store.gone.extend(spilled);
    }

    /// The files let go meanwhile (in `store.gone`) deleted on a worker, the lock released
    /// first: nothing is started under it.
    pub(super) fn release(&self, mut store: MutexGuard<'_, Store>) {
        let gone = std::mem::take(&mut store.gone);
        drop(store);
        let Some(spill) = self.spill.get().cloned().filter(|_| !gone.is_empty()) else {
            return;
        };
        kernel::work::run("terminal-park", move || {
            for s in gone {
                spill.remove(&s.token);
            }
        });
    }

    /// The oldest rows past `limit` let go, by their counts: whole files of the oldest let
    /// go, the oldest one left cut when it's read; then the parked ones in memory. Nothing
    /// is read for it.
    pub(super) fn trim(&self, store: &mut Store, limit: usize) {
        let mut extra = store.total().saturating_sub(limit);
        let mut gone = Vec::new();
        while extra > 0 && !store.spilled.is_empty() {
            let oldest = &mut store.spilled[0];
            if oldest.len() <= extra {
                extra -= oldest.len();
                gone.push(store.spilled.remove(0));
            } else {
                oldest.skip += extra;
                extra = 0;
            }
        }
        store.gone.extend(gone);
        // Then those on their way (older than the parked ones), cut when they arrive.
        let on_the_way = store.moving.saturating_sub(store.moving_skip).min(extra);
        store.moving_skip += on_the_way;
        extra -= on_the_way;
        if extra > 0 {
            let keep = store.parked.len().saturating_sub(extra);
            store.parked.keep(keep);
        }
    }

    /// Its rows out of memory read back (the files read with the lock let go), put before the
    /// parked ones (they're older). One that can't be read is lost (said in the log).
    pub(super) fn read_spilled(&self) {
        let Some(spill) = self.spill.get() else { return };
        let (spilled, generation) = {
            let mut store = lock(&self.store);
            // Nothing out, or rows on their way (a spill writing): not now (decided under the
            // lock: a spill and a read never cross).
            if store.spilled.is_empty() || store.moving > 0 {
                return;
            }
            let spilled = std::mem::take(&mut store.spilled);
            store.moving += spilled.iter().map(Spilled::len).sum::<usize>();
            (spilled, store.generation)
        };
        let moving: usize = spilled.iter().map(Spilled::len).sum();
        let mut back = Parked::default();
        for s in spilled {
            let (rows, skip) = (s.rows, s.skip);
            let read = spill.take(&s.token).and_then(|bytes| Parked::decode(&bytes, s.kept));
            match read {
                Some(mut older) => {
                    older.keep(rows - skip);
                    back.append(older);
                }
                None => tracing::warn!(rows, "a terminal's history wasn't read back"),
            }
        }
        let mut store = lock(&self.store);
        if store.generation == generation {
            let skip = store.moving_skip.min(moving);
            store.moving_skip -= skip;
            store.moving = store.moving.saturating_sub(moving);
            self.landed.notify_all();
            back.keep(back.len().saturating_sub(skip));
            back.append(std::mem::take(&mut store.parked));
            store.parked = back;
        }
        self.counted(&store);
    }

    /// The parked rows out of memory now, if it hasn't been drawn for [`SPILL_AFTER`], isn't
    /// scrolled back (what's shown would be in them) and has enough newly parked. Encoded and
    /// written with the lock let go.
    pub(super) fn spill_if_due(&self) {
        let Some(spill) = self.spill.get() else { return };
        let now = now_ms();
        let failed = self.spill_failed.load(Ordering::Relaxed);
        if !self.parked.load(Ordering::Acquire)
            || self.restoring.load(Ordering::Acquire)
            || self.used.load(Ordering::Relaxed) + self.spill_after.load(Ordering::Relaxed) > now
            || (failed > 0 && now < failed + SPILL_RETRY.as_millis() as u64)
            || !spill.ready()
        {
            return;
        }
        let (mut parked, generation) = {
            let mut store = lock(&self.store);
            // Rows on their way (a read under way): not now (decided under the lock).
            if store.scrolled > 0 || store.parked.len() < PARK_LEAST || store.moving > 0 {
                return;
            }
            let parked = std::mem::take(&mut store.parked);
            store.moving += parked.len();
            (parked, store.generation)
        };
        let rows = parked.len();
        let (bytes, kept) = parked.encode();
        let token = spill.write(&bytes);
        let failed_at = if token.is_some() { 0 } else { now_ms().max(1) };
        self.spill_failed.store(failed_at, Ordering::Relaxed);
        let mut store = lock(&self.store);
        if store.generation != generation {
            // Let go meanwhile (erased, forgotten): so are these.
            if let Some(token) = token {
                store.gone.push(Spilled { token, kept, rows, skip: 0 });
            }
            self.counted(&store);
            self.release(store);
            return;
        }
        store.moving = store.moving.saturating_sub(rows);
        self.landed.notify_all();
        // Its oldest let go meanwhile (a lower limit): cut when read, or now.
        let skip = store.moving_skip.min(rows);
        store.moving_skip -= skip;
        match token {
            Some(token) => store.spilled.push(Spilled { token, kept, rows, skip }),
            // Not written: kept in memory as it was, before what was parked meanwhile; not
            // tried again for a while.
            None => match Parked::decode(&bytes, kept) {
                Some(mut back) => {
                    back.keep(rows - skip);
                    back.append(std::mem::take(&mut store.parked));
                    store.parked = back;
                }
                None => tracing::warn!(rows, "a terminal's history was lost"),
            },
        }
        self.trim(&mut store, self.limit.load(Ordering::Relaxed));
        self.counted(&store);
        self.release(store);
        drop(bytes);
        kernel::memory::release_free();
    }
}
