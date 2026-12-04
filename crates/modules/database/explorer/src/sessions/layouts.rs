//! The grids' layouts kept per table and per source, followed as they change, written later in the background.

use super::*;

/// The pool the layouts are written on.
const LAYOUTS_POOL: &str = "db-layouts";

impl Sessions {
    /// The layouts are kept in `store` too (the project's folder), each change written
    /// once `quiet` passed without another; those it had are read now.
    pub fn set_layout_store(&self, store: Arc<dyn LayoutStore>, quiet: Duration) {
        let kept = store.load();
        let mut layouts = self.layouts.locked();
        layouts.kept = kept;
        layouts.store = Some(store);
        layouts.quiet = quiet;
    }

    /// Where file `path`'s layouts are known by (`None`: outside the project).
    pub(super) fn layout_key(&self, path: &Path, table: &database::TableRef) -> Option<LayoutKey> {
        let source = database::layouts::file_source(&self.root, path)?;
        Some(LayoutKey { source, table: table.clone() })
    }

    /// The layout kept for `table` of file `path`.
    pub fn layout(&self, path: &Path, table: &database::TableRef) -> Option<GridLayout> {
        let layouts = self.layouts.locked();
        if layouts.store.is_some()
            && let Some(key) = self.layout_key(path, table)
        {
            return layouts.kept.iter().rev().find(|(k, _)| *k == key).map(|(_, l)| l.clone());
        }
        layouts.outside.get(&(path.to_path_buf(), table.clone())).cloned()
    }

    /// Keeps `layout` for `table` of file `path`: a project's file's written to its folder
    /// in the background (once changes stop for a moment; unchanged: nothing), another's
    /// kept while the project is open.
    pub fn keep_layout(&self, path: &Path, table: &database::TableRef, layout: GridLayout) {
        let mut layouts = self.layouts.locked();
        let key = self.layout_key(path, table).filter(|_| layouts.store.is_some());
        let Some(key) = key else {
            layouts.outside.insert((path.to_path_buf(), table.clone()), layout);
            return;
        };
        if layouts.kept.last().is_some_and(|(k, l)| *k == key && *l == layout) {
            return;
        }
        database::layouts::keep(&mut layouts.kept, key, layout);
        layouts.version += 1;
        self.write_later(&mut layouts);
    }

    /// The layouts of file `path`'s tables following its structure's `changes` (a column
    /// or a table renamed keeps its layout; a dropped one loses it), written as any change.
    pub fn follow_layouts(&self, path: &Path, changes: &[database::SchemaChange]) {
        let mut layouts = self.layouts.locked();
        // The file's own, outside the project: followed in place.
        let outside: Vec<(LayoutKey, GridLayout)> = layouts
            .outside
            .iter()
            .filter(|((p, _), _)| p == path)
            .map(|((_, t), l)| (LayoutKey { source: String::new(), table: t.clone() }, l.clone()))
            .collect();
        if !outside.is_empty() {
            let mut moved = outside;
            database::layouts::follow(&mut moved, "", changes);
            layouts.outside.retain(|(p, _), _| p != path);
            for (key, layout) in moved {
                layouts.outside.insert((path.to_path_buf(), key.table), layout);
            }
        }
        let Some(source) = database::layouts::file_source(&self.root, path) else { return };
        if layouts.store.is_none()
            || !database::layouts::follow(&mut layouts.kept, &source, changes)
        {
            return;
        }
        layouts.version += 1;
        self.write_later(&mut layouts);
    }

    /// Where configured source `id`'s layouts are known by (its id).
    pub(super) fn source_key(id: DataSourceId, table: &database::TableRef) -> LayoutKey {
        LayoutKey { source: id.to_string(), table: table.clone() }
    }

    /// The layout kept for `table` of configured source `id`.
    pub fn source_layout(
        &self,
        id: DataSourceId,
        table: &database::TableRef,
    ) -> Option<GridLayout> {
        let layouts = self.layouts.locked();
        let key = Self::source_key(id, table);
        if layouts.store.is_some() {
            return layouts.kept.iter().rev().find(|(k, _)| *k == key).map(|(_, l)| l.clone());
        }
        layouts.outside.get(&(PathBuf::from(key.source), table.clone())).cloned()
    }

    /// Keeps `layout` for `table` of configured source `id` (as a file's, by its id).
    pub fn keep_source_layout(
        &self,
        id: DataSourceId,
        table: &database::TableRef,
        layout: GridLayout,
    ) {
        let mut layouts = self.layouts.locked();
        let key = Self::source_key(id, table);
        if layouts.store.is_none() {
            layouts.outside.insert((PathBuf::from(key.source), table.clone()), layout);
            return;
        }
        if layouts.kept.last().is_some_and(|(k, l)| *k == key && *l == layout) {
            return;
        }
        database::layouts::keep(&mut layouts.kept, key, layout);
        self.write_layouts_later(layouts);
    }

    /// Configured source `id`'s layouts following its structure's `changes`.
    pub fn follow_source_layouts(&self, id: DataSourceId, changes: &[database::SchemaChange]) {
        let mut layouts = self.layouts.locked();
        if layouts.store.is_none()
            || !database::layouts::follow(&mut layouts.kept, &id.to_string(), changes)
        {
            return;
        }
        self.write_layouts_later(layouts);
    }

    /// A change of the kept layouts written in the background (once they stop changing).
    pub(super) fn write_layouts_later(&self, mut layouts: std::sync::MutexGuard<'_, Layouts>) {
        layouts.version += 1;
        self.write_later(&mut layouts);
    }

    /// The kept layouts written once `quiet` passed without another change: each change
    /// puts it off (on the process's clock; at once on a runtime the tests drive).
    fn write_later(&self, layouts: &mut Layouts) {
        // Queued at once already (a runtime without a clock: the tests'): it writes the newest.
        if layouts.queued {
            return;
        }
        let shared = Arc::clone(&self.layouts);
        let work = kernel::work::Work::on(LAYOUTS_POOL).in_background();
        let job: kernel::work::Job = Box::new(move || write_layouts(&shared));
        layouts.due = kernel::work::Runner::after(&self.runtime, layouts.quiet, work, job);
        layouts.queued = layouts.due.is_none();
    }
}
