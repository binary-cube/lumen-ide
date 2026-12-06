//! Changed files as a tree (git: a commit's in the Log, a file's history's, the working
//! tree's in Changes; a remote project's files to upload): the shared tree's rows
//! ([`crate::tree_view`]: the files' icons by type, folders with their chevron sliding open,
//! the indentation guides, hover, the keys, several chosen, the scrollbar), and
//! more — folders with a single child folded onto one row (`FrontOffice/AI/Service/Chat`)
//! with how many files they hold, each file's state (its letter, its name colored: added
//! green, modified blue, deleted grey and struck through, renamed with its old name), the
//! count on top, a search over names and paths (fuzzy, as Go to File: the folders with
//! something found stay, what matched lit) and a Tree / List switch (kept in the project).
//! Keys as in the project tree: ← → fold and open, ↵ the change; Expand / Collapse All.
//! Several files can be chosen (⌘ / Ctrl-click one more, ⇧-click a range, ⌘A all shown):
//! a folder chosen is the files under it.
//!
//! The rows, their keys and the texts beside their names are worked out when the files, the
//! search or what's open change, never per frame; a frame draws only the rows in view. A row
//! is known by its path (a file's, a folder's), so what's chosen stays chosen when the files
//! change.

mod input;
mod paint;
mod rows;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use i18n::{t, tr};
use kernel::{FuzzyStyle, Point, Rect, Rgba};
use render_api::Layer;
use text_layout::{Font, TextSystem};
use ui_kit::draw_text;

use crate::control::{Control, Press};
use crate::ds::{self};
use crate::list_view::{ListEvent, ListLook, RowLook};
use crate::search_field::SearchField;
use crate::tree::FileIcons;
use crate::tree_view::TreeView;
use crate::{Palette, PressMods, ViewerKey};
use rows::{ChangedRows, RowKey, Target};

/// Paths: words start after `/ . _ -` (as Go to File).
const PATHS: FuzzyStyle = FuzzyStyle {
    separators: &['/', '.', '_', '-', ' '],
    consecutive_bonus: 15,
    boundary_bonus: 10,
    gap_penalty: true,
    prefer_boundaries: true,
};

/// How a file changed: its letter and its name's color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangeState {
    Added,
    Modified,
    Deleted,
    Renamed,
    /// New, not tracked yet.
    Untracked,
    /// Changed on both sides (a merge's, a server's).
    Conflicted,
    /// Couldn't go (offline, refused): its note says why.
    Failed,
}

/// A changed file (relative to the root, with `/`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: String,
    /// Where it was, for a rename.
    pub old_path: Option<String>,
    pub state: ChangeState,
    /// Said after its name, muted (why it couldn't go).
    pub note: Option<String>,
}

impl ChangedFile {
    pub fn new(path: impl Into<String>, state: ChangeState) -> Self {
        Self { path: path.into(), old_path: None, state, note: None }
    }
}

/// What a row is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKind {
    /// A folder (its path, the folders folded onto it in its label) holding `count` files.
    Folder { key: String, label: String, count: usize, expanded: bool },
    /// File `index` (of the list given); the bytes of its label the search matched.
    File { index: usize, lit: Vec<usize> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub depth: usize,
    pub kind: RowKind,
}

/// What a press or a key asks of the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeEvent {
    /// File `i`'s change (a double click, ↵).
    Open(usize),
}

/// The parts of its head that take a click (the rows are the shared tree's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Search,
    Mode,
    ExpandAll,
    CollapseAll,
}

/// The header's height (the count and its buttons, the search), logical pixels.
const HEADER_H: f32 = 34.0;
const SEARCH_H: f32 = 28.0;
/// The narrowest the search may be in a head of one row; narrower, it goes under.
const ROW_SEARCH_MIN: f32 = 140.0;

/// A head of one row: the count, the search, the buttons — aligned with what's beside the
/// tree (the log's filter bar). Logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadRow {
    /// The row's height (what it's centered in).
    pub row: f32,
    /// The whole head's (the rows start under it).
    pub total: f32,
}

pub struct FilesTree {
    files: Vec<ChangedFile>,
    /// The header's count: a message taking `{count}` (`changed_files.changed` unless set).
    pub count_key: &'static str,
    /// Its head in one row, as tall as given (`None`: the count with the buttons, the search
    /// under them).
    pub head_row: Option<HeadRow>,
    /// At the last paint its head was in one row (there was room for the search in it).
    in_row: bool,
    /// The files the search found (all without one): what a folder chosen holds.
    found: Vec<usize>,
    /// A plain list (sorted by path) rather than a tree.
    pub flat: bool,
    collapsed: HashSet<String>,
    /// Its search (the app's search field: ×, ⌘A; the caret only while it has the keys).
    pub query: SearchField,
    /// The search has the keys; it was pressed (a drag selects in it).
    pub searching: bool,
    selecting: bool,
    rows: Vec<Row>,
    /// Each row's key, and the text after its name (a folder's count, a file's old name and
    /// note), made with the rows.
    keys: Vec<RowKey>,
    texts: Vec<String>,
    /// Every file's key (in the files' order), and what every file's and folder's key stands
    /// for: made when the files change.
    file_keys: Vec<RowKey>,
    targets: HashMap<RowKey, Target>,
    /// Changes whenever the rows do.
    generation: u64,
    /// The rows as the shared tree shows them (chosen, scrolled, moved through).
    nodes: TreeView<RowKey>,
    /// Its head's parts drawn last, and the one under the mouse.
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    /// Where the rows were drawn last.
    list: Rect,
    icons: RefCell<FileIcons>,
}

impl Default for FilesTree {
    fn default() -> Self {
        let look =
            ListLook { multi: true, fold_by_chevron: true, bar_hides: true, ..ListLook::default() };
        Self {
            files: Vec::new(),
            count_key: "changed_files.changed",
            head_row: None,
            in_row: false,
            found: Vec::new(),
            flat: false,
            collapsed: HashSet::new(),
            query: SearchField::default(),
            searching: false,
            selecting: false,
            rows: Vec::new(),
            keys: Vec::new(),
            texts: Vec::new(),
            file_keys: Vec::new(),
            targets: HashMap::new(),
            generation: 0,
            nodes: TreeView::new(look),
            hits: Vec::new(),
            hover: None,
            list: Rect::default(),
            icons: RefCell::new(FileIcons::default()),
        }
    }
}

impl std::fmt::Debug for FilesTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilesTree").field("files", &self.files.len()).finish_non_exhaustive()
    }
}

/// A folder of the tree being built: its subfolders and files (indexes), by name.
#[derive(Default)]
struct Folder {
    folders: std::collections::BTreeMap<String, Folder>,
    files: Vec<(String, usize)>,
}

impl Folder {
    fn count(&self) -> usize {
        self.files.len() + self.folders.values().map(Folder::count).sum::<usize>()
    }
}

impl FilesTree {
    /// The files shown (what's chosen — by path —, what's open and the search kept).
    pub fn set_files(&mut self, files: Vec<ChangedFile>) {
        if files == self.files {
            return;
        }
        self.files = files;
        self.file_keys = self.files.iter().map(|f| rows::key_of((false, &f.path))).collect();
        self.targets =
            self.file_keys.iter().enumerate().map(|(i, k)| (*k, Target::File(i))).collect();
        for folder in self.all_folders() {
            self.targets.insert(rows::key_of((true, &folder)), Target::Folder(folder));
        }
        self.rebuild();
    }

    pub fn files(&self) -> &[ChangedFile] {
        &self.files
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The files chosen (indexes, in the files' order): the rows chosen's — a folder's: the
    /// files found under it.
    pub fn chosen(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for key in self.nodes.list().selection() {
            match self.targets.get(key) {
                Some(Target::File(i)) => out.push(*i),
                Some(Target::Folder(folder)) => out.extend(self.files_under(folder)),
                None => {}
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Every row and file shown chosen (⌘A). `false`: none shown.
    pub fn choose_all(&mut self) -> bool {
        let found = self.found.iter().filter_map(|&i| self.file_keys.get(i).copied());
        let keys: Vec<RowKey> = self.keys.iter().copied().chain(found).collect();
        self.nodes.list_mut().select_also(keys);
        !self.found.is_empty()
    }

    /// The files found under `folder`.
    fn files_under<'a>(&'a self, folder: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.found.iter().copied().filter(move |&f| {
            self.files[f].path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// The file chosen (its index).
    pub fn selected_file(&self) -> Option<usize> {
        match self.targets.get(self.nodes.list().chosen()?) {
            Some(Target::File(i)) => Some(*i),
            _ => None,
        }
    }

    /// The row chosen (its place among the rows).
    #[cfg(test)]
    fn selected_row(&self) -> Option<usize> {
        let chosen = self.nodes.list().chosen()?;
        self.keys.iter().position(|k| k == chosen)
    }

    /// The rows as the shared tree reads them (nothing to draw them with), beside the tree.
    fn split(&mut self) -> (&mut TreeView<RowKey>, ChangedRows<'_>) {
        let source = ChangedRows {
            rows: &self.rows,
            keys: &self.keys,
            texts: &self.texts,
            files: &self.files,
            flat: self.flat,
            generation: self.generation,
            look: None,
        };
        (&mut self.nodes, source)
    }

    /// Tree or list (the project's choice).
    pub fn set_flat(&mut self, flat: bool) {
        if self.flat != flat {
            self.flat = flat;
            self.rebuild();
        }
    }

    /// Every folder open (Expand All) or closed (Collapse All).
    pub fn expand_all(&mut self, open: bool) {
        self.collapsed.clear();
        if !open {
            for row in &self.rows {
                if let RowKind::Folder { key, .. } = &row.kind {
                    self.collapsed.insert(key.clone());
                }
            }
            // The folders hidden inside closed ones close too.
            let all = self.all_folders();
            self.collapsed.extend(all);
        }
        self.rebuild();
    }

    fn all_folders(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .files
            .iter()
            .flat_map(|f| f.path.match_indices('/').map(move |(i, _)| f.path[..i].to_owned()))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The rows again (the files, the search, the folders open or the mode changed).
    pub fn rebuild(&mut self) {
        let query: Vec<char> = self.query.text().trim().to_lowercase().chars().collect();
        // The files found (all, without a search) and what matched in their names.
        let mut found: Vec<(usize, Vec<usize>)> = Vec::new();
        for (i, f) in self.files.iter().enumerate() {
            if query.is_empty() {
                found.push((i, Vec::new()));
            } else if let Some((_, lit)) = kernel::fuzzy_match(&f.path, &query, &PATHS) {
                // Lit within the name (what a row shows of it).
                let start = f.path.rfind('/').map_or(0, |s| s + 1);
                let lit = if self.flat {
                    lit
                } else {
                    lit.into_iter().filter(|&b| b >= start).map(|b| b - start).collect()
                };
                found.push((i, lit));
            }
        }
        self.found = found.iter().map(|(i, _)| *i).collect();
        self.rows = if self.flat {
            let mut rows: Vec<(usize, Vec<usize>)> = found;
            rows.sort_by(|a, b| self.files[a.0].path.cmp(&self.files[b.0].path));
            rows.into_iter()
                .map(|(index, lit)| Row { depth: 0, kind: RowKind::File { index, lit } })
                .collect()
        } else {
            let mut root = Folder::default();
            for (i, lit) in &found {
                let path = &self.files[*i].path;
                let mut folder = &mut root;
                let mut parts: Vec<&str> = path.split('/').collect();
                let name = parts.pop().unwrap_or_default();
                for part in parts {
                    folder = folder.folders.entry(part.to_owned()).or_default();
                }
                folder.files.push((name.to_owned(), *i));
                let _ = lit;
            }
            let lits: std::collections::HashMap<usize, Vec<usize>> = found.into_iter().collect();
            let mut rows = Vec::new();
            // While searching, every folder with something found is open.
            let collapsed = if query.is_empty() { self.collapsed.clone() } else { HashSet::new() };
            flatten((&root, "", 0), (&collapsed, &lits), &mut rows);
            rows
        };
        self.keys = self.rows.iter().map(|r| self.key_of(&r.kind)).collect();
        self.texts = self.rows.iter().map(|r| self.text_after(&r.kind)).collect();
        self.generation = self.generation.wrapping_add(1);
    }

    /// Row `kind`'s key: its path's (a file's, a folder's).
    fn key_of(&self, kind: &RowKind) -> RowKey {
        match kind {
            RowKind::File { index, .. } => {
                self.file_keys.get(*index).copied().unwrap_or(RowKey::NONE)
            }
            RowKind::Folder { key, .. } => rows::key_of((true, key)),
        }
    }

    /// What row `kind` says after its name: a folder's count, a file's old name and note.
    fn text_after(&self, kind: &RowKind) -> String {
        match kind {
            RowKind::Folder { count, .. } => tr!("changed_files.count", count = *count),
            RowKind::File { index, .. } => {
                let Some(file) = self.files.get(*index) else { return String::new() };
                let old =
                    file.old_path.as_deref().map(|o| tr!("changed_files.renamed_from", name = o));
                match (old, file.note.as_deref()) {
                    (Some(old), Some(note)) => format!("{old}  {note}"),
                    (Some(old), None) => old,
                    (None, Some(note)) => note.to_owned(),
                    (None, None) => String::new(),
                }
            }
        }
    }

    /// Folder `key` opened or closed.
    fn toggle(&mut self, key: &str) {
        if !self.collapsed.remove(key) {
            self.collapsed.insert(key.to_owned());
        }
        self.rebuild();
    }

    /// The folder row `key` stands for opened or closed (the tree told its fold first).
    fn toggle_key(&mut self, key: RowKey) {
        let folder = self.rows.iter().zip(&self.keys).find_map(|(r, k)| match &r.kind {
            RowKind::Folder { key: path, .. } if *k == key => Some(path.clone()),
            _ => None,
        });
        if let Some(folder) = folder {
            self.toggle(&folder);
        }
    }
}

/// `folder`'s rows under `prefix` at `depth`: its folders first (one holding only one
/// folder folded onto it), then its files.
fn flatten(
    (folder, prefix, depth): (&Folder, &str, usize),
    (collapsed, lits): (&HashSet<String>, &std::collections::HashMap<usize, Vec<usize>>),
    rows: &mut Vec<Row>,
) {
    for (name, mut child) in &folder.folders {
        let mut key = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        let mut label = name.clone();
        // A folder holding only a folder: one row.
        while child.files.is_empty()
            && child.folders.len() == 1
            && let Some((inner, next)) = child.folders.iter().next()
        {
            key = format!("{key}/{inner}");
            label = format!("{label}/{inner}");
            child = next;
        }
        let expanded = !collapsed.contains(&key);
        rows.push(Row {
            depth,
            kind: RowKind::Folder { key: key.clone(), label, count: child.count(), expanded },
        });
        if expanded {
            flatten((child, &key, depth + 1), (collapsed, lits), rows);
        }
    }
    let mut files = folder.files.clone();
    files.sort();
    for (_, index) in files {
        let lit = lits.get(&index).cloned().unwrap_or_default();
        rows.push(Row { depth, kind: RowKind::File { index, lit } });
    }
}

/// A file's letter and its color.
pub fn state_mark(state: ChangeState, p: &Palette) -> (&'static str, Rgba) {
    match state {
        ChangeState::Added => ("A", p.vcs_added),
        ChangeState::Untracked => ("?", p.vcs_added),
        ChangeState::Deleted => ("D", p.text_muted),
        ChangeState::Renamed => ("R", p.vcs_modified),
        ChangeState::Conflicted => ("U", p.danger),
        ChangeState::Modified => ("M", p.vcs_modified),
        ChangeState::Failed => ("!", p.warning),
    }
}

/// A file's name color by its state (added green, modified blue, deleted grey).
pub(crate) fn name_color(state: ChangeState, p: &Palette) -> Rgba {
    match state {
        ChangeState::Added | ChangeState::Untracked => p.vcs_added,
        ChangeState::Modified | ChangeState::Renamed => p.vcs_modified,
        ChangeState::Deleted => p.text_muted,
        ChangeState::Conflicted => p.danger,
        ChangeState::Failed => p.text,
    }
}

/// `label` drawn at `(x, baseline)` in runs of one color (the bytes `lit`: `lit_color`).
/// Returns its width.
pub fn draw_lit(
    (layer, text): (&mut Layer, &mut TextSystem),
    (font, label, (x, baseline)): (&Font, &str, (f32, f32)),
    ((color, lit_color), lit): ((Rgba, Rgba), &[usize]),
) -> f32 {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut lit_run = lit.contains(&0);
    for (i, _) in label.char_indices().skip(1) {
        let here = lit.contains(&i);
        if here != lit_run {
            runs.push((start..i, lit_run));
            (start, lit_run) = (i, here);
        }
    }
    runs.push((start..label.len(), lit_run));
    let mut width = 0.0;
    for (range, is_lit) in runs {
        let before =
            if range.start == 0 { 0.0 } else { text.shape_line(&label[..range.start], font).width };
        let shaped = text.shape_line(&label[range], font);
        draw_text(layer, (&shaped, (x + before, baseline), if is_lit { lit_color } else { color }));
        width = before + shaped.width;
    }
    width
}

/// A files tree as a form's control: a press on a row, its search or its buttons (⌘ / ⇧ add
/// to the choice), its scrollbar's thumb held; with the focus its keys and its search; what
/// a press or a key opened is written to `event`.
pub struct TreePart<'a> {
    pub tree: &'a mut FilesTree,
    pub event: &'a mut Option<TreeEvent>,
}

impl std::fmt::Debug for TreePart<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TreePart").finish_non_exhaustive()
    }
}

impl crate::control::Control for TreePart<'_> {
    fn hit(&self, p: Point) -> bool {
        self.tree.contains(p)
    }

    fn press_with(&mut self, p: Point, clicks: u32, mods: PressMods) -> crate::control::Press {
        match self.tree.press_with(p, clicks, mods) {
            Some(event) => {
                *self.event = event;
                crate::control::Press::Held
            }
            None => crate::control::Press::Ignored,
        }
    }

    fn drag(&mut self, p: Point) -> bool {
        self.tree.drag(p)
    }

    fn release(&mut self) -> bool {
        self.tree.release()
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        self.tree.hover(p.unwrap_or(crate::control::NOWHERE))
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        self.tree.scroll_by(dy)
    }

    fn focusable(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, reach: crate::KeyReach) -> bool {
        match self.tree.key_with(key, reach) {
            Some(event) => {
                *self.event = event;
                true
            }
            None => false,
        }
    }

    fn text(&mut self, typed: &str) -> bool {
        self.tree.text_input(typed)
    }

    fn selected_text(&self) -> Option<String> {
        self.tree.selected_text()
    }

    fn command(&mut self, id: &str) -> bool {
        self.tree.command(id)
    }

    fn cursor(&self, p: Point) -> Option<crate::ViewerCursor> {
        self.tree.cursor_at(p)
    }

    fn tooltip(&self, p: Point) -> Option<crate::Tip> {
        self.tree.tooltip_at(p)
    }

    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.tree.next_frame()
    }
}

#[cfg(test)]
#[path = "../tests/unit/changed_files.rs"]
mod tests;
