//! The files attached to a data source's consoles: kept, saved, attached and detached.

use super::*;

impl Consoles {
    /// A number changing with each attachment, detachment or move of one: the files' bars
    /// look again when it does.
    pub fn attachments(&self) -> u64 {
        self.attachments.load(std::sync::atomic::Ordering::Acquire)
    }

    pub(super) fn bump_attachments(&self) {
        self.attachments.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        self.indexes.wake_app();
    }

    pub(super) fn loaded_files(&self) -> MutexGuard<'_, Specs> {
        self.files.loaded("attached SQL files'")
    }

    pub(super) fn persist_files(&self, list: Vec<ConsoleSpec>) {
        self.files.persist(&self.runtime(), list, "attached SQL files'");
    }

    /// Every SQL file of the project attached to a source.
    pub fn attached_files(&self) -> Vec<ConsoleSpec> {
        self.loaded_files().clone().unwrap_or_default()
    }

    /// The attachment of the project's SQL file `path` (`None`: not attached, or no
    /// project's SQL file).
    pub fn attached_of(&self, path: &Path) -> Option<ConsoleSpec> {
        let relative = database::console::attachable(&self.root, path)?;
        self.loaded_files().as_ref()?.iter().find(|s| s.file == relative).cloned()
    }

    /// The project's SQL file `path` attached to `source` (the same attachment kept when it
    /// already is; another source's: its database and schema let go, its connection
    /// closed — a transaction left open rolled back, said). `None`: not a SQL file of the
    /// project.
    pub fn attach(&self, path: &Path, source: DataSourceId) -> Option<ConsoleSpec> {
        let relative = database::console::attachable(&self.root, path)?;
        let production = self.access().is_some_and(|a| a.production(source));
        let (spec, all, retired) = {
            let mut files = self.loaded_files();
            let list = files.get_or_insert_with(Vec::new);
            match list.iter_mut().find(|s| s.file == relative) {
                Some(found) if found.source == source => return Some(found.clone()),
                Some(found) => {
                    found.source = source;
                    found.database = None;
                    found.schema = None;
                    found.tx = database::console::TxMode::default_for(production);
                    (found.clone(), list.clone(), true)
                }
                None => {
                    let mut spec = ConsoleSpec::attached(source, relative);
                    spec.tx = database::console::TxMode::default_for(production);
                    list.push(spec.clone());
                    (spec, list.clone(), false)
                }
            }
        };
        if retired {
            self.retire(spec.id);
        }
        tracing::info!(file = %spec.file.display(), %source, "a SQL file attached to a source");
        self.persist_files(all);
        self.bump_attachments();
        Some(spec)
    }

    /// The project's SQL file `path` detached from its source: it leaves the list, its
    /// connection closed (a transaction left open rolled back, said). The attachment it
    /// had, if any.
    pub fn detach(&self, path: &Path) -> Option<ConsoleSpec> {
        let relative = database::console::attachable(&self.root, path)?;
        let (gone, all) = {
            let mut files = self.loaded_files();
            let list = files.as_mut()?;
            let at = list.iter().position(|s| s.file == relative)?;
            (list.remove(at), list.clone())
        };
        self.retire(gone.id);
        self.checks.forget(self, path);
        tracing::info!(file = %gone.file.display(), "a SQL file detached from its source");
        self.persist_files(all);
        self.bump_attachments();
        Some(gone)
    }
}
