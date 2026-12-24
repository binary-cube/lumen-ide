//! The consoles following their files: moved, deleted or changed on the disk, their consoles moved, retired or read again.

use super::*;

impl Consoles {
    /// Follows the consoles' files on the project's bus (until the subscriptions go): a
    /// rename or move, whoever made it ([`FileRenamed`]); a deletion ([`EntriesDeleted`]);
    /// the disk's changes ([`EntriesChanged`]: another program's rename is announced as one).
    ///
    /// [`FileRenamed`]: workspace::events::FileRenamed
    /// [`EntriesDeleted`]: workspace::events::EntriesDeleted
    /// [`EntriesChanged`]: workspace::events::EntriesChanged
    pub fn follow(self: &Arc<Self>) -> Vec<Subscription> {
        use database::events::{DataChanged, DataSourcesChanged, SchemaInvalidated};
        use workspace::events::{EntriesChanged, EntriesDeleted, FileRenamed, ReindexRequested};
        let (renamed, deleted, changed) =
            (Arc::downgrade(self), Arc::downgrade(self), Arc::downgrade(self));
        // The schemas for completion: read again when stale, forgotten with the caches.
        let indexes = Arc::downgrade(&self.indexes);
        let (stale, structure, purged) = (indexes.clone(), indexes.clone(), indexes);
        let sources = Arc::downgrade(self);
        vec![
            self.events.subscribe(move |e: &SchemaInvalidated| {
                if let Some(indexes) = stale.upgrade() {
                    indexes.invalidate(e.source);
                }
            }),
            self.events.subscribe(move |e: &DataChanged| {
                if e.structure
                    && let Some(indexes) = structure.upgrade()
                {
                    indexes.invalidate(e.source);
                }
            }),
            self.events.subscribe(move |_: &DataSourcesChanged| {
                if let Some(consoles) = sources.upgrade()
                    && let Some(access) = consoles.access()
                {
                    consoles.indexes.sources_changed(access.as_ref());
                }
            }),
            self.events.subscribe(move |_: &ReindexRequested| {
                if let Some(indexes) = purged.upgrade() {
                    indexes.purge();
                }
            }),
            self.events.subscribe(move |e: &FileRenamed| {
                if let Some(consoles) = renamed.upgrade() {
                    consoles.moved(&e.from, &e.to);
                }
            }),
            self.events.subscribe(move |e: &EntriesDeleted| {
                if let Some(consoles) = deleted.upgrade() {
                    consoles.deleted(&e.paths);
                }
            }),
            self.events.subscribe(move |e: &EntriesChanged| {
                if let Some(consoles) = changed.upgrade() {
                    consoles.disk_changed(&e.paths);
                }
            }),
        ]
    }

    /// `path` is the consoles' folder, inside it, or holds it.
    pub(super) fn touches(&self, path: &Path) -> bool {
        let folder = database::console::folder(&self.root);
        path.starts_with(&folder) || folder.starts_with(path)
    }

    /// Console `id`, its file now at `path` (told by its bar when the tab follows the file):
    /// followed if the bus hadn't said so yet. `None`: no console of this id is that file.
    pub fn follow_file(&self, id: ConsoleId, path: &Path) -> Option<ConsoleSpec> {
        let spec = self.spec(id)?;
        let file = spec.path(&self.root);
        if file != path {
            self.moved(&file, path);
        }
        self.spec(id).filter(|s| s.path(&self.root) == path)
    }

    /// An attached file is `path`, inside it, or holds it (`path` is anywhere in the
    /// project: only the attached files read are looked at).
    pub(super) fn touches_files(&self, path: &Path) -> bool {
        let root = &self.root;
        self.loaded_files()
            .iter()
            .flatten()
            .any(|s| s.path(root).starts_with(path) || path.starts_with(s.path(root)))
    }

    /// `from` (a console's or an attached file, or a folder holding some) was moved to `to`:
    /// each follows — a console renamed within its source's folder is the same one, moved
    /// to another source's folder that source's (its database and schema let go), out of
    /// the consoles' folder into the project an attached file of the same source (said),
    /// elsewhere a plain file (it leaves the list, said); an attached file renamed or moved
    /// in the project stays attached, moved into a source's consoles' folder it's that
    /// source's console, out of the project (or no SQL file any more) it's detached (said).
    pub(super) fn moved(&self, from: &Path, to: &Path) {
        let consoles = self.touches(from) || self.touches(to);
        if !consoles && !self.touches_files(from) {
            return;
        }
        let root = self.root.clone();
        let mut renamed = Vec::new();
        let mut retired = Vec::new();
        let mut kept_attached = Vec::new();
        let mut detached = Vec::new();
        let (all, files) = {
            let mut specs = self.loaded();
            let mut attached = self.loaded_files();
            let (Some(list), Some(files)) = (specs.as_mut(), attached.as_mut()) else { return };
            let (before, files_before) = (list.clone(), files.clone());
            let mut kept = Vec::with_capacity(list.len());
            let mut kept_files = Vec::with_capacity(files.len());
            let consoles_then_files = std::mem::take(list)
                .into_iter()
                .chain(std::mem::take(files))
                .collect::<Vec<ConsoleSpec>>();
            for mut spec in consoles_then_files {
                let Some(new) = workspace::clipboard::moved_path(&spec.path(&root), from, to)
                else {
                    if spec.is_attached() {
                        kept_files.push(spec);
                    } else {
                        kept.push(spec);
                    }
                    continue;
                };
                if let Some((source, name)) = database::console::identify(&root, &new) {
                    if source != spec.source {
                        spec.source = source;
                        spec.database = None;
                        spec.schema = None;
                        retired.push((spec.id, None));
                    }
                    spec.kind = database::console::ConsoleKind::Console;
                    spec.file = database::console::relative_file(source, &name);
                    spec.name = name;
                    renamed.push(spec.id);
                    kept.push(spec);
                } else if let Some(relative) = database::console::attachable(&root, &new) {
                    // A console moved into the project keeps its source (and everything).
                    if !spec.is_attached() {
                        kept_attached.push((spec.name.clone(), relative.clone(), spec.source));
                    }
                    let attached = ConsoleSpec::attached(spec.source, relative);
                    spec.kind = attached.kind;
                    spec.name = attached.name;
                    spec.file = attached.file;
                    renamed.push(spec.id);
                    kept_files.push(spec);
                } else if spec.is_attached() {
                    detached.push((spec.id, spec.name.clone()));
                } else {
                    retired.push((spec.id, Some((spec, new))));
                }
            }
            keep_followed(&mut kept, &renamed);
            keep_followed(&mut kept_files, &renamed);
            *list = kept;
            *files = kept_files;
            (
                (*list != before).then(|| list.clone()),
                (*files != files_before).then(|| files.clone()),
            )
        };
        self.tell_moved(retired, detached, kept_attached);
        for id in &renamed {
            if let Some(runner) = self.runner_of(*id) {
                runner.renamed(self.context_of(*id));
            }
        }
        self.persist_moved((all, files), !renamed.is_empty());
    }

    /// The lists changed by a move written (`renamed`: some console followed it): the
    /// attachments told again when the files' list or a name changed.
    fn persist_moved(
        &self,
        (all, files): (Option<Vec<ConsoleSpec>>, Option<Vec<ConsoleSpec>>),
        renamed: bool,
    ) {
        if let Some(all) = all {
            self.persist(all);
        }
        let files_changed = files.is_some();
        if let Some(files) = files {
            self.persist_files(files);
        }
        if files_changed || renamed {
            self.bump_attachments();
        }
    }

    /// What the move did that the user is told: a console that left its folder (now a plain
    /// file), a file detached (out of the project), a console kept attached in the project.
    fn tell_moved(
        &self,
        retired: Vec<(ConsoleId, Option<(ConsoleSpec, PathBuf)>)>,
        detached: Vec<(ConsoleId, String)>,
        kept_attached: Vec<(String, PathBuf, DataSourceId)>,
    ) {
        let source_name = |source: DataSourceId| {
            self.access().and_then(|a| a.source(source)).map(|b| b.name).unwrap_or_default()
        };
        for (id, left) in retired {
            self.retire(id);
            if let Some((spec, file)) = left {
                let file = file.file_name().map(|n| n.to_string_lossy().into_owned());
                self.notify(workbench_model::Notification::info(i18n::tr!(
                    "console.left_folder",
                    name = spec.name,
                    file = file.unwrap_or_default(),
                    source = source_name(spec.source)
                )));
            }
        }
        for (id, name) in detached {
            self.retire(id);
            self.notify(workbench_model::Notification::info(i18n::tr!(
                "console.detached_on_move",
                name = name
            )));
        }
        for (name, file, source) in kept_attached {
            let file =
                file.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>();
            self.notify(workbench_model::Notification::info(i18n::tr!(
                "console.kept_attached",
                name = name,
                file = file.join("/"),
                source = source_name(source)
            )));
        }
    }

    /// `paths` were deleted: their consoles and attached files leave their lists (their
    /// runners too).
    pub(super) fn deleted(&self, paths: &[PathBuf]) {
        if !paths.iter().any(|p| self.touches(p) || self.touches_files(p)) {
            return;
        }
        let was_deleted =
            |s: &ConsoleSpec| workspace::delete::was_deleted(&s.path(&self.root), paths);
        let (gone, all) = {
            let mut specs = self.loaded();
            let Some(list) = specs.as_mut() else { return };
            let (gone, kept): (Vec<ConsoleSpec>, Vec<ConsoleSpec>) =
                std::mem::take(list).into_iter().partition(was_deleted);
            *list = kept;
            (gone, list.clone())
        };
        let (gone_files, files) = {
            let mut attached = self.loaded_files();
            let Some(list) = attached.as_mut() else { return };
            let (gone, kept): (Vec<ConsoleSpec>, Vec<ConsoleSpec>) =
                std::mem::take(list).into_iter().partition(was_deleted);
            *list = kept;
            (gone, list.clone())
        };
        for spec in gone.iter().chain(&gone_files) {
            self.retire(spec.id);
        }
        if !gone.is_empty() {
            self.persist(all);
        }
        if !gone_files.is_empty() {
            self.persist_files(files);
            self.bump_attachments();
        }
    }

    /// The disk's changes (another program's, the watcher's): a console's file gone with
    /// one `.sql` file new beside it (or, alone, anywhere) was renamed — announced as such
    /// ([`workspace::events::FileRenamed`]: the tabs, the tree and the consoles follow it);
    /// one gone with none is deleted (announced too: its saved tab closes). An attached
    /// file gone with one SQL file new in its folder was renamed: the attachment follows
    /// (the project's files are the app's to follow, so nothing's announced); one gone with
    /// none stays attached (it may come back: another branch checked out).
    pub(super) fn disk_changed(&self, paths: &[PathBuf]) {
        let sql = |p: &Path| {
            p.extension().and_then(|x| x.to_str()).is_some_and(|x| {
                database::console::SQL_EXTENSIONS.iter().any(|e| x.eq_ignore_ascii_case(e))
            })
        };
        // A SQL file, or a folder (the lists' own files, written often, aren't looked at).
        let relevant = |p: &PathBuf| p.extension().is_none() || sql(p);
        if !paths.iter().any(relevant) {
            return;
        }
        self.files_disk_changed(paths, &sql);
        if !paths.iter().any(|p| self.touches(p) && relevant(p)) {
            return;
        }
        let known: Vec<PathBuf> = {
            let specs = self.loaded();
            specs.iter().flatten().map(|s| s.path(&self.root)).collect()
        };
        let gone: Vec<PathBuf> = known
            .iter()
            .filter(|k| paths.iter().any(|p| k.starts_with(p)) && !crate::FILES.exists(k))
            .cloned()
            .collect();
        if gone.is_empty() {
            return;
        }
        let console_sql = |p: &Path| {
            p.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("sql"))
        };
        let mut new: Vec<PathBuf> = paths
            .iter()
            .filter(|p| console_sql(p) && !known.contains(p) && crate::FILES.is_file(p))
            .cloned()
            .collect();
        let mut pairs = Vec::new();
        let mut deleted = Vec::new();
        if gone.len() == 1 && new.len() == 1 {
            pairs.push((gone[0].clone(), new.remove(0)));
        } else {
            // In each folder: one gone and one new there is a rename; anything else is told
            // apart only as deletions (the new files join their folder's list by themselves).
            for old in &gone {
                let here = |p: &&PathBuf| p.parent() == old.parent();
                let new_here: Vec<&PathBuf> = new.iter().filter(here).collect();
                match (gone.iter().filter(here).count(), new_here.as_slice()) {
                    (1, [to]) => pairs.push((old.clone(), (*to).clone())),
                    _ => deleted.push(old.clone()),
                }
            }
        }
        for (from, to) in pairs {
            tracing::info!(from = %from.display(), to = %to.display(), "a console's file renamed on disk");
            self.events.publish(&workspace::events::FileRenamed { from, to });
        }
        if !deleted.is_empty() {
            self.events.publish(&workspace::events::EntriesDeleted { paths: deleted });
        }
    }

    /// The disk's changes to the attached files (see [`Self::disk_changed`]).
    pub(super) fn files_disk_changed(&self, paths: &[PathBuf], sql: &dyn Fn(&Path) -> bool) {
        let known: Vec<PathBuf> = {
            let files = self.loaded_files();
            files.iter().flatten().map(|s| s.path(&self.root)).collect()
        };
        if known.is_empty() {
            return;
        }
        let gone: Vec<&PathBuf> = known
            .iter()
            .filter(|k| paths.iter().any(|p| k.starts_with(p)) && !crate::FILES.exists(k))
            .collect();
        for old in &gone {
            let here = |p: &&PathBuf| p.parent() == old.parent();
            let new_here: Vec<&PathBuf> = paths
                .iter()
                .filter(|p| sql(p) && !known.contains(p) && crate::FILES.is_file(p))
                .filter(here)
                .collect();
            let gone_here = gone.iter().filter(|p| p.parent() == old.parent()).count();
            if let (1, [to]) = (gone_here, new_here.as_slice()) {
                tracing::info!(from = %old.display(), to = %to.display(), "an attached SQL file renamed on disk");
                self.moved(old, to);
            }
        }
    }

    /// Console `id`'s runner forgotten (its node leaves the Services window): its
    /// transaction rolled back (said), its connection closed.
    pub(super) fn retire(&self, id: ConsoleId) {
        let runner = {
            let mut runners = self.runners.locked();
            let at = runners.iter().position(|r| r.console() == id);
            at.map(|at| runners.remove(at))
        };
        let Some(runner) = runner else { return };
        if runner.in_transaction() {
            self.notify(workbench_model::Notification::warning(i18n::tr!(
                "console.rolled_back_on_move",
                name = runner.name()
            )));
            runner.abandon();
        } else {
            runner.disconnect();
        }
    }
}

/// One of the same file joined before (put there by hand, attached anew): the one followed
/// (`renamed`) stays.
fn keep_followed(kept: &mut Vec<ConsoleSpec>, renamed: &[ConsoleId]) {
    let followed: Vec<PathBuf> =
        kept.iter().filter(|s| renamed.contains(&s.id)).map(|s| s.file.clone()).collect();
    kept.retain(|s| renamed.contains(&s.id) || !followed.contains(&s.file));
}
