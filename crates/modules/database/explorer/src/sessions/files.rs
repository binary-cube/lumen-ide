//! The data files opened as sources (a CSV, a SQLite file), followed when moved, released when nobody uses them.

use super::*;

impl Sessions {
    /// The files shown by themselves now (a SQLite file, a CSV opened from the project):
    /// their path, their source's id and their driver's, by path.
    pub fn open_files(&self) -> Vec<(PathBuf, DataSourceId, String)> {
        let files = self.files.locked();
        let mut out: Vec<(PathBuf, DataSourceId, String)> =
            files.values().map(|f| (f.path.clone(), f.id, f.driver.clone())).collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// File `path`'s worker, opened by itself with `driver` (a SQLite file, a CSV), its
    /// target's `options` given (a CSV's sample): one per file, shared by the views showing
    /// it, closed when the last [`FileLease`] goes. An error if no driver has that id.
    pub fn open_file(
        self: &Arc<Self>,
        path: &Path,
        driver: &str,
        options: &[(&str, String)],
    ) -> Result<(SessionWorker, FileLease), database::DbError> {
        // A file configured as a source is that source (its id, its read-only).
        let configured = self.catalog.source_of_file_with(&self.root, path, |s| s.driver == driver);
        let key = self.identities().key(path);
        let (id, first) = {
            let mut files = self.files.locked();
            let fresh = configured.as_ref().map_or_else(DataSourceId::new, |s| s.id);
            let entry = files.entry(key).or_insert_with(|| OpenFile {
                path: path.to_path_buf(),
                id: fresh,
                users: 0,
                driver: driver.to_owned(),
            });
            entry.users += 1;
            (entry.id, entry.users == 1)
        };
        let lease = FileLease { sessions: Arc::downgrade(self), id };
        if first {
            // The "Database" window lists the files shown by themselves.
            self.events
                .publish(&database::events::DataSourcesChanged { scope: database::Scope::Project });
        }
        if let Some(worker) = self.get(id) {
            return Ok((worker, lease));
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut source = DataSource::new(name, driver, database::Scope::Project);
        source.id = id;
        source.file = Some(path.to_path_buf());
        source.secrets = database::SecretPolicy::Never;
        source.read_only = configured.is_some_and(|c| c.read_only);
        for (key, value) in options {
            source.target.options.insert((*key).to_owned(), value.clone());
        }
        let worker = self.open_source(&source, Secret::new(""))?;
        // The file's grids' layouts follow its structure's changes (before they're said).
        let (sessions, file) = (Arc::downgrade(self), path.to_path_buf());
        worker.on_altered(Arc::new(move |changes| {
            if let Some(sessions) = sessions.upgrade() {
                sessions.follow_layouts(&file, changes);
            }
        }));
        Ok((worker, lease))
    }

    /// `from` (a file, or a folder holding some) was renamed or moved to `to`: what's kept
    /// of its files follows — the sessions open on them are closed, to open again at the new
    /// path with the next request, a file shown by itself is known by its new path, a
    /// configured source's file is changed (its name too, when it was the file's), the
    /// grids' layouts are kept under the new path.
    pub fn file_moved(&self, from: &Path, to: &Path) {
        use workspace::clipboard::moved_path;
        let reopened: Vec<DataSourceId> = {
            let mut targets = self.file_targets.locked();
            targets
                .iter_mut()
                .filter_map(|(id, path)| {
                    *path = moved_path(path, from, to)?;
                    Some(*id)
                })
                .collect()
        };
        // Their sessions open again at the new path at the next request (a CSV's reads its
        // file by its path).
        for id in reopened {
            if let Some(worker) = self.get(id) {
                worker.close_now();
            }
        }
        let shown = self.rekey_shown(from, to);
        self.move_sources(from, to);
        self.move_layouts(from, to);
        // The "Database" window lists the files shown by themselves.
        if shown {
            self.events
                .publish(&database::events::DataSourcesChanged { scope: database::Scope::Project });
        }
    }

    /// The files shown by themselves under `from`: known by their new path (their key
    /// worked out outside the lock). Whether there were any.
    fn rekey_shown(&self, from: &Path, to: &Path) -> bool {
        use workspace::clipboard::moved_path;
        let moved: Vec<(FileKey, PathBuf)> = {
            let files = self.files.locked();
            files
                .iter()
                .filter_map(|(k, f)| Some((k.clone(), moved_path(&f.path, from, to)?)))
                .collect()
        };
        let rekeyed: Vec<(FileKey, PathBuf, FileKey)> = moved
            .into_iter()
            .map(|(old, new)| (old, new.clone(), self.identities().key(&new)))
            .collect();
        let shown = !rekeyed.is_empty();
        if shown {
            let mut files = self.files.locked();
            for (old, path, key) in rekeyed {
                if let Some(mut entry) = files.remove(&old) {
                    entry.path = path;
                    files.insert(key, entry);
                }
            }
        }
        shown
    }

    /// The configured sources of a file under `from`: their file changed (their name too,
    /// when it was the file's).
    fn move_sources(&self, from: &Path, to: &Path) {
        use workspace::clipboard::moved_path;
        let name_of = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
        for source in self.catalog.all() {
            let Some(file) = source.file_in(&self.root) else { continue };
            let Some(new) = moved_path(&file, from, to) else { continue };
            let mut changed = source.clone();
            if name_of(&file).is_some_and(|n| n == source.name)
                && let Some(name) = name_of(&new)
            {
                changed.name = name;
            }
            changed.file = Some(database::source::stored_path(&new, &self.root));
            if let Err(why) = self.catalog.update(changed) {
                tracing::warn!(error = %why, "a data source's file didn't follow its rename");
            }
        }
    }

    /// The grids' layouts kept by a file's path under `from`: kept under the new one.
    fn move_layouts(&self, from: &Path, to: &Path) {
        use workspace::clipboard::moved_path;
        let mut layouts = self.layouts.locked();
        let mut changed = false;
        for (key, _) in &mut layouts.kept {
            let Some(new) = moved_path(&self.root.join(&key.source), from, to) else { continue };
            if let Some(source) = database::layouts::file_source(&self.root, &new) {
                key.source = source;
                changed = true;
            }
        }
        let outside: Vec<(PathBuf, database::TableRef)> = layouts
            .outside
            .keys()
            .filter(|(p, _)| moved_path(p, from, to).is_some())
            .cloned()
            .collect();
        for (path, table) in outside {
            if let (Some(layout), Some(new)) = (
                layouts.outside.remove(&(path.clone(), table.clone())),
                moved_path(&path, from, to),
            ) {
                layouts.outside.insert((new, table), layout);
            }
        }
        if changed && layouts.store.is_some() {
            self.write_layouts_later(layouts);
        } else {
            drop(layouts);
        }
    }

    /// The views using file `path`'s source (by any way to the file).
    pub fn file_users(&self, path: &Path) -> usize {
        let key = self.identities().key(path);
        self.files.locked().get(&key).map_or(0, |f| f.users)
    }

    /// A view stopped using the file of source `id`: its source closed with the last one.
    pub(super) fn release_file(&self, id: DataSourceId) {
        let gone = {
            let mut files = self.files.locked();
            let key = files.iter().find(|(_, f)| f.id == id).map(|(k, _)| k.clone());
            match key.as_ref().and_then(|k| Some((k, files.get_mut(k)?))) {
                Some((_, entry)) if entry.users > 1 => {
                    entry.users -= 1;
                    None
                }
                Some((key, _)) => {
                    let key = key.clone();
                    files.remove(&key).map(|f| f.id)
                }
                None => None,
            }
        };
        if let Some(id) = gone {
            self.close(id);
            self.events
                .publish(&database::events::DataSourcesChanged { scope: database::Scope::Project });
        }
    }
}
