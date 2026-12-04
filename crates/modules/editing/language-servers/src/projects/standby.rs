//! A project's servers while it's not in front: parked after a while, brought back, closed, their caches purged.

use super::*;

impl ProjectServers {
    /// This project's window came forward: it's served again, the others wait to stop.
    pub(super) fn brought_forward(&self) {
        for other in all().iter().filter(|p| p.id != self.id) {
            other.went_behind();
        }
        self.with(|s| {
            s.behind = None;
            if std::mem::take(&mut s.parked) {
                let waiting: Vec<DocumentId> =
                    s.docs.iter().filter(|(_, d)| d.server.is_none()).map(|(id, _)| *id).collect();
                for document in waiting {
                    self.route(s, document);
                }
            }
        });
        (self.wake)();
    }

    /// Another project's window is in front: after the idle time (none: never), this one's
    /// servers stop until it comes forward. Waits on its own thread, ended by coming forward.
    pub(super) fn went_behind(&self) {
        let forced = BEHIND_AFTER.lock().ok().and_then(|t| *t);
        if let Some(after) = forced.or(settings::config().idle) {
            self.park_after(after);
        }
    }

    /// Its window lost the keyboard: after a long while (the idle time, at least
    /// [`LEFT_AFTER`]; no idle time: never), its servers stop until it comes forward.
    pub(super) fn left(&self) {
        let forced = LEFT_FORCED.lock().ok().and_then(|t| *t);
        let after = forced.or_else(|| settings::config().idle.map(|idle| idle.max(LEFT_AFTER)));
        if let Some(after) = after {
            self.park_after(after);
        }
    }

    /// Its servers stop after `after`, unless they do sooner already or it comes forward.
    pub(super) fn park_after(&self, after: Duration) {
        let me = self.me.clone();
        self.with(|s| {
            kernel::work::Later::sooner(
                &mut s.behind,
                ("lsp-behind", after, move || {
                    if let Some(me) = me.upgrade() {
                        me.park();
                    }
                }),
            );
        });
    }

    /// Still behind: its servers stop, its documents answered by the built-in engine.
    pub(super) fn park(&self) {
        let gone = self.with(|s| {
            if s.behind.is_none() || s.parked {
                return Vec::new();
            }
            s.parked = true;
            for doc in s.docs.values_mut() {
                doc.server = None;
            }
            std::mem::take(&mut s.servers)
        });
        for server in &gone {
            server.client.stop();
        }
        drop(gone);
        (self.wake)();
    }

    /// The project closed: its servers stop.
    pub(super) fn close(&self) {
        let servers = self.with(|s| {
            s.behind = None;
            s.docs.clear();
            std::mem::take(&mut s.servers)
        });
        drop(servers);
    }

    /// "Clear and Rebuild Caches": the servers writing in their own folder stop, the project's
    /// servers' folders (`<root>/<project dir>/lsp/`) are removed and the documents those
    /// servers had start them again — off the UI thread (a server takes a moment to
    /// stop; the folder can't go before), nothing started meanwhile.
    pub fn purge_caches(&self) {
        let gone = self.with(|s| {
            s.purging = true;
            let (gone, kept): (Vec<Running>, Vec<Running>) =
                std::mem::take(&mut s.servers).into_iter().partition(|r| r.cache.is_some());
            s.servers = kept;
            for doc in s.docs.values_mut() {
                if doc.server.is_some_and(|id| gone.iter().any(|r| r.id == id)) {
                    doc.server = None;
                }
            }
            gone
        });
        let me = self.me.clone();
        let folder = kernel::paths::project_data(&self.root).join("lsp");
        let purge = move || {
            for server in &gone {
                server.client.stop();
            }
            let until = std::time::Instant::now() + Duration::from_secs(10);
            for server in &gone {
                server.client.ending().wait_until(until);
            }
            drop(gone);
            if let Err(e) = language_servers_infra::remove_tree(&folder) {
                tracing::warn!(
                    folder = %folder.display(),
                    error = %e,
                    "the language servers' folder can't be removed"
                );
            }
            if let Some(me) = me.upgrade() {
                me.with(|s| {
                    s.purging = false;
                    let waiting: Vec<DocumentId> = s
                        .docs
                        .iter()
                        .filter(|(_, d)| d.server.is_none())
                        .map(|(id, _)| *id)
                        .collect();
                    for document in waiting {
                        me.route(s, document);
                    }
                });
                (me.wake)();
            }
            tracing::info!("the language servers' folders were cleared");
        };
        kernel::work::run("lsp-purge", purge);
    }
}
