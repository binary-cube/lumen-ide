//! The tree's data: its rows composed from what the sources answered, asked again, their replies and changes taken.

use super::*;

impl DatabaseWindow {
    /// The sources as the tree shows them: the configured ones (the project's, then the
    /// global ones), then the files shown by themselves that aren't.
    pub(super) fn compose(&mut self) {
        let Some(sessions) = self.sessions.clone() else {
            self.tree.set_sources(Vec::new());
            self.tree.set_notices(Vec::new());
            return;
        };
        let catalog = sessions.catalog();
        let mut notices = Vec::new();
        for scope in [Scope::Project, Scope::Global] {
            if let Listed::Unreadable(why) = catalog.list(scope) {
                notices.push((scope, i18n::tr!("datasources.unreadable", why = why.as_str())));
            } else if let Some(why) = catalog.write_error(scope) {
                notices.push((scope, i18n::tr!("datasources.unwritten", why = why.as_str())));
            }
        }
        let root = sessions.root().to_path_buf();
        let folders = catalog.folders();
        let failed = self.feed.model().failed.get();
        let link = |id: DataSourceId| {
            if sessions.get(id).is_some_and(|w| w.connected()) {
                Link::Open
            } else if failed.contains(&id) {
                Link::Failed
            } else {
                Link::Closed
            }
        };
        let mut sources: Vec<TreeSource> = catalog
            .all()
            .iter()
            .map(|s| {
                let mut source = tree_source(&sessions, s, (Some(s.scope), s.file_in(&root)));
                source.color = database::folders::effective_color(s, &folders);
                source.production = database::folders::effective_production(s, &folders);
                source.transaction = sessions.console_transaction(s.id);
                source.link = link(s.id);
                source
            })
            .collect();
        let identities = sessions.identities();
        for (path, id, driver) in sessions.open_files() {
            // A file configured as a source is listed once, by whatever way it was opened.
            if sources
                .iter()
                .any(|s| s.id == id || s.file.as_deref().is_some_and(|f| identities.same(f, &path)))
            {
                continue;
            }
            let name = kernel::paths::file_name(&path);
            let mut source = DataSource::new(name, driver, Scope::Project);
            source.id = id;
            source.file = Some(path.clone());
            let mut shown = tree_source(&sessions, &source, (None, Some(path)));
            shown.link = link(source.id);
            sources.push(shown);
        }
        // The readers of sources gone go too (a server's databases' with their source).
        let tree = &self.tree;
        let kept: Vec<DataSourceId> = (self.feed.model().reading().into_iter())
            .filter(|id| {
                let base = tree.base_of(*id);
                sources.iter().any(|s| s.id == *id || s.id == base)
            })
            .collect();
        self.feed.send(FeedMessage::Keep(kept));
        self.feed.drain();
        self.tree.set_sources(sources);
        self.tree.set_folders(folders);
        self.tree.set_notices(notices);
        let needs = self.tree.open_needs();
        self.ask(needs);
    }

    /// The rows made again if something changed; the selection kept (or moved to the
    /// nearest row shown).
    pub(super) fn refresh_rows(&mut self) {
        if !self.stale {
            return;
        }
        self.stale = false;
        let rows = self.tree.rows(&ListFilter::new(self.filter.text()), &words());
        // The same rows again (a change elsewhere): the tree keeps what it worked out.
        if rows != self.rows {
            self.rows = rows;
            self.generation = self.generation.wrapping_add(1);
        }
    }

    /// Reads what the tree needs, each through its source's worker (made if needed; one
    /// that can't be had is said in the tree).
    pub(super) fn ask(&mut self, needs: Vec<Need>) {
        self.feed.send(FeedMessage::Ask(needs));
        self.feed.drain();
        for (id, e) in self.feed.model().take_unreachable() {
            if self.tree.source(id).is_some_and(|s| s.databases) {
                self.tree.set_databases(id, Err(message(&e)));
            } else {
                self.tree.set_tables(id, Err(message(&e)));
            }
        }
        self.stale = true;
    }

    /// Source `id`'s databases as the tree lists them: the one its session is on read by
    /// the source itself (its own identity: its consoles, grids and completion as before),
    /// each other one by an identity of its own (kept in the catalog, so a session opens
    /// it there), connected only when opened.
    pub(super) fn database_list(
        &self,
        id: DataSourceId,
        names: Vec<String>,
        current: Option<String>,
    ) -> Vec<crate::tree::TreeDatabase> {
        let Some(sessions) = &self.sessions else { return Vec::new() };
        let configured = sessions.catalog().get(id).map(|s| s.target.database).unwrap_or_default();
        let own = current.or_else(|| (!configured.is_empty()).then_some(configured));
        let mut names = names;
        if let Some(own) = &own
            && !names.contains(own)
        {
            names.push(own.clone());
        }
        names
            .into_iter()
            .map(|name| {
                let default = own.as_deref() == Some(name.as_str());
                let id = if default { id } else { sessions.catalog().database_id(id, &name) };
                crate::tree::TreeDatabase { name, id, default }
            })
            .collect()
    }

    /// The readers' replies taken, put in the tree. `true` if any came.
    pub(super) fn take_replies(&mut self) -> bool {
        self.feed.send(FeedMessage::Take);
        self.feed.drain();
        self.take_came()
    }

    /// What came from the feed, put in the tree: the replies, then what changed. `true` if
    /// anything did.
    fn take_came(&mut self) -> bool {
        let mut came = false;
        let taken = self.feed.model().take_came();
        for (need, result) in taken.reads {
            came = true;
            match (need, result) {
                (Need::Tables(id), Ok(Response::Tables(tables))) => {
                    // A server's version, shown beside its name.
                    if self.source(id).is_some_and(|s| s.file.is_none())
                        && let Some(worker) = self.sessions.as_ref().and_then(|s| s.get(id))
                    {
                        self.tree.set_server(id, worker.server());
                    }
                    self.tree.set_tables(id, Ok(tables));
                    let needs = self.tree.open_needs();
                    self.ask(needs);
                }
                (Need::Tables(id), Err(e)) => self.tree.set_tables(id, Err(message(&e))),
                (Need::Databases(id), Ok(Response::Databases { names, current })) => {
                    if let Some(worker) = self.sessions.as_ref().and_then(|s| s.get(id)) {
                        self.tree.set_server(id, worker.server());
                    }
                    let list = self.database_list(id, names, current);
                    self.tree.set_databases(id, Ok(list));
                    let needs = self.tree.open_needs();
                    self.ask(needs);
                }
                (Need::Databases(id), Err(e)) => self.tree.set_databases(id, Err(message(&e))),
                (Need::Structure(id, table), Ok(Response::Structure(s))) => {
                    self.tree.set_structure(id, table, Ok(s));
                }
                (Need::Structure(id, table), Err(e)) => {
                    self.tree.set_structure(id, table, Err(message(&e)));
                }
                _ => {}
            }
        }
        if came {
            self.stale = true;
            self.open_waiting_schema();
        }
        came | self.changed(taken.changed)
    }

    /// What the project said changed, merged: the sources listed again, a source read
    /// again; and what the sessions said (the failed marks) taken in first.
    pub(super) fn take_changes(&mut self) -> bool {
        let failed = self.feed.model().failed.stamp();
        self.feed.drain();
        let marks = self.feed.model().failed.stamp() != failed;
        self.take_came() | marks
    }

    /// `keys` (what changed) followed: the sources listed again, a source read again.
    fn changed(&mut self, keys: Vec<Change>) -> bool {
        if keys.is_empty() {
            return false;
        }
        for change in keys {
            match change {
                Change::Sources => self.compose(),
                Change::Structure(id) => self.refresh_source(id),
            }
        }
        self.stale = true;
        true
    }

    /// Source `id` read again (what's open in it).
    pub(super) fn refresh_source(&mut self, id: DataSourceId) {
        if self.tree.source(id).is_none() {
            return;
        }
        self.feed.send(FeedMessage::Forget(id));
        self.feed.drain();
        let needs = self.tree.refresh(id);
        self.ask(needs);
    }

    /// Refresh asked by the user (of `source`, else of everything): read again here, and
    /// what else knows the schemas (a console's completion) told they're stale.
    pub(super) fn refresh_asked(&mut self, source: Option<DataSourceId>) {
        let ids: Vec<DataSourceId> = match source {
            Some(id) => vec![id],
            None => self.tree.sources().iter().map(|s| s.id).collect(),
        };
        if let Some(sessions) = &self.sessions {
            // A server's database: its source's (the consoles' indexes are its source's,
            // one per database).
            let mut told = Vec::new();
            for id in &ids {
                let source = self.tree.base_of(*id);
                if !told.contains(&source) {
                    told.push(source);
                    sessions.events().publish(&database::events::SchemaInvalidated { source });
                }
            }
        }
        match source {
            Some(id) => self.refresh_source(id),
            None => self.refresh_all(),
        }
    }

    /// Everything read again: the lists, then every open source.
    pub fn refresh_all(&mut self) {
        self.compose();
        let ids: Vec<DataSourceId> = self.tree.sources().iter().map(|s| s.id).collect();
        for id in ids {
            self.refresh_source(id);
        }
    }
}
