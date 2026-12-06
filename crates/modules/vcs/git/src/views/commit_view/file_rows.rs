//! The staged and unstaged files as the shared list shows them (`ui_components::list_view`):
//! each list's rows (the files' places, in the order [`CommitView::list`] gives) made again
//! only when the files are read again, read where they are — a row's name and folder are
//! slices of its path, nothing made per frame. A row shows its checkbox (ticked on the staged
//! list), its state's badge, its name and its folder. What's chosen stays the screen's (the
//! file shown beside the lists, the ones marked with it, the keys moving across both lists):
//! the lists are told it only when it changes.

use ui_components::list_view::{ListLook, ListSource, ListView, Row, RowIcon, RowLook};

use super::*;

/// The room on each side of a row's highlight (logical pixels): less than a list's, the
/// rows reaching nearly to their card's edges.
const ROW_INSET: f32 = 4.0;

/// The room between a card's head and its first row (logical pixels).
pub(super) const ROWS_TOP: f32 = 6.0;

/// What the lists were last told was chosen: the file shown, what was marked (its version),
/// the rows (their generation).
type Told = (Option<(String, bool)>, u64, u64);

/// The two lists (staged, then not staged): their views, their rows, when they were made.
#[derive(Debug)]
pub(super) struct FileLists {
    pub(super) views: [ListView<usize>; 2],
    pub(super) rows: [Vec<usize>; 2],
    made: Option<reactive::Generation>,
    pub(super) generation: u64,
    told: [Option<Told>; 2],
}

impl Default for FileLists {
    fn default() -> Self {
        // The rows' highlight reaching nearly to the card's edges.
        let look = ListLook { bar_hides: true, row_inset: ROW_INSET, ..ListLook::default() };
        Self {
            views: [ListView::new(look), ListView::new(look)],
            rows: [Vec::new(), Vec::new()],
            made: None,
            generation: 0,
            told: [None, None],
        }
    }
}

/// A list's files, as the shared list reads them.
pub(super) struct FileRows<'a> {
    pub(super) files: &'a [StagedFile],
    pub(super) rows: &'a [usize],
    pub(super) staged: bool,
    pub(super) generation: u64,
    /// What the states' signs are drawn with (only while painting).
    pub(super) look: Option<RowLook<'a>>,
}

impl ListSource for FileRows<'_> {
    type Key = usize;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, i: usize) -> usize {
        self.rows.get(i).copied().unwrap_or(usize::MAX)
    }

    fn row(&self, i: usize) -> Row<'_> {
        let Some(file) = self.rows.get(i).and_then(|&f| self.files.get(f)) else {
            return Row::new("");
        };
        let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
        let state = if self.staged { file.staged } else { file.unstaged };
        let sign = self
            .look
            .zip(state)
            .and_then(|(look, s)| look.change(crate::views::files_tree::change_state(s)));
        let icon = sign.map_or(RowIcon::None, RowIcon::Sign);
        let row = Row::new(name).icon(icon).check(Some(self.staged));
        if folder.is_empty() { row } else { row.detail(folder) }
    }
}

impl CommitView {
    /// Each list's rows made again if the files were read again since.
    pub(super) fn lay_lists(&mut self) {
        let stamp = self.staging.model().files.stamp();
        if self.file_lists.made == Some(stamp) {
            return;
        }
        self.file_lists.rows = [self.list(true), self.list(false)];
        self.file_lists.made = Some(stamp);
        self.file_lists.generation = self.file_lists.generation.wrapping_add(1);
    }

    /// The list `staged` says told what's chosen on it, when that changed: the file shown
    /// (if it's on it), the others marked with it.
    pub(super) fn tell_list(&mut self, staged: bool) {
        let which = usize::from(!staged);
        let lists = &self.file_lists;
        let selected = self.staging.model().selected.get();
        let same = lists.told[which].as_ref().is_some_and(|(shown, marked, generation)| {
            shown == selected && *marked == self.marked_version && *generation == lists.generation
        });
        if same {
            return;
        }
        let files = self.staging.model().files.get();
        let on_it = selected.as_ref().filter(|(_, on)| *on == staged);
        // The list's files by path, once for this change.
        let places: std::collections::HashMap<&str, usize> = match on_it {
            Some(_) => lists.rows[which]
                .iter()
                .filter_map(|&i| Some((files.get(i)?.path.as_str(), i)))
                .collect(),
            None => std::collections::HashMap::new(),
        };
        let shown = on_it.and_then(|(path, _)| places.get(path.as_str()).copied());
        let marked: Vec<usize> =
            self.marked.iter().filter_map(|path| places.get(path.as_str()).copied()).collect();
        let told = (selected.clone(), self.marked_version, self.file_lists.generation);
        let view = &mut self.file_lists.views[which];
        view.clear_selection();
        match shown {
            Some(i) => view.choose(i),
            None => view.cursor_mut().forget(),
        }
        view.select_also(marked);
        self.file_lists.told[which] = Some(told);
    }

    /// What's marked, to change it (the lists told again at their next paint).
    pub(super) fn marked_mut(&mut self) -> &mut std::collections::BTreeSet<String> {
        self.marked_version = self.marked_version.wrapping_add(1);
        &mut self.marked
    }
}
