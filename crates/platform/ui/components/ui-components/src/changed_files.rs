//! Changed files as a tree (git: a commit's in the Log, a file's history's, the working
//! tree's in Changes; a remote project's files to upload): the project tree's rows (the
//! files' icons by type, folders with their chevron, the indentation guides, hover and
//! selection: [`crate::tree`]), and
//! more — folders with a single child folded onto one row (`FrontOffice/AI/Service/Chat`)
//! with how many files they hold, each file's state (its letter, its name colored: added
//! green, modified blue, deleted grey and struck through, renamed with its old name), the
//! count on top, a search over names and paths (fuzzy, as Go to File: the folders with
//! something found stay, what matched lit) and a Tree / List switch (kept in the project).
//! Keys as in the project tree: ← → fold and open, ↵ the change; Expand / Collapse All.
//! Several files can be chosen (⌘ / Ctrl-click one more, ⇧-click a range, ⌘A all shown):
//! a folder chosen is the files under it.
//!
//! The rows are worked out when the files, the search or what's open change, never per
//! frame; a frame draws only the rows in view.

mod input;
mod paint;
use std::collections::HashSet;

use i18n::{t, tr};
use kernel::{FuzzyStyle, Point, Rect, Rgba};
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_kit::draw_text;

use crate::control::{Control, Press};
use crate::ds::{self};
use crate::search_field::SearchField;
use crate::tree::{self, EntryIcon, EntryLayout, FileIcons, TreeList};
use crate::{EdgeScrollbar, Palette, PressMods, ViewerKey};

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

/// The parts that take a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Row(usize),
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
    /// The files chosen (indexes), and the row a ⇧-click's range starts from.
    marked: HashSet<usize>,
    anchor: Option<RowKind>,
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
    /// The row chosen, by what it is (it stays itself when rows change).
    selected: Option<RowKind>,
    scroll: f32,
    bar: EdgeScrollbar,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    list: Rect,
    row_h: f32,
    icons: FileIcons,
}

impl Default for FilesTree {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            count_key: "changed_files.changed",
            head_row: None,
            in_row: false,
            marked: HashSet::new(),
            anchor: None,
            found: Vec::new(),
            flat: false,
            collapsed: HashSet::new(),
            query: SearchField::default(),
            searching: false,
            selecting: false,
            rows: Vec::new(),
            selected: None,
            scroll: 0.0,
            bar: EdgeScrollbar::default(),
            hits: Vec::new(),
            hover: None,
            list: Rect::default(),
            row_h: 0.0,
            icons: FileIcons::default(),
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
    /// The files shown (the selection — by path —, what's open and the search kept).
    pub fn set_files(&mut self, files: Vec<ChangedFile>) {
        if files == self.files {
            return;
        }
        let chosen = self.selected_file().map(|i| self.files[i].path.clone());
        let marked: HashSet<String> =
            self.marked.iter().filter_map(|&i| self.files.get(i)).map(|f| f.path.clone()).collect();
        self.files = files;
        self.selected = None;
        self.anchor = None;
        self.marked =
            (0..self.files.len()).filter(|&i| marked.contains(&self.files[i].path)).collect();
        self.rebuild();
        if let Some(path) = chosen
            && let Some(i) = self.files.iter().position(|f| f.path == path)
        {
            self.selected = Some(RowKind::File { index: i, lit: Vec::new() });
        }
    }

    pub fn files(&self) -> &[ChangedFile] {
        &self.files
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The files chosen (indexes, in the files' order): the rows marked — a folder's files —
    /// else the row chosen's.
    pub fn chosen(&self) -> Vec<usize> {
        let mut out: Vec<usize> = if self.marked.is_empty() {
            self.selected_row().map(|i| self.files_of(i)).unwrap_or_default()
        } else {
            self.marked.iter().copied().collect()
        };
        out.sort_unstable();
        out
    }

    /// Every file shown chosen (⌘A). `false`: none shown.
    pub fn choose_all(&mut self) -> bool {
        self.marked = self.found.iter().copied().collect();
        !self.marked.is_empty()
    }

    /// The files row `i` stands for: a file, or the files found under a folder.
    fn files_of(&self, i: usize) -> Vec<usize> {
        match self.rows.get(i).map(|r| &r.kind) {
            Some(RowKind::File { index, .. }) => vec![*index],
            Some(RowKind::Folder { key, .. }) => {
                let prefix = format!("{key}/");
                self.found
                    .iter()
                    .copied()
                    .filter(|&f| self.files[f].path.starts_with(&prefix))
                    .collect()
            }
            None => Vec::new(),
        }
    }

    /// Row `i` is chosen: its file is (a folder: all of its).
    fn is_marked(&self, i: usize) -> bool {
        let files = self.files_of(i);
        !files.is_empty() && files.iter().all(|f| self.marked.contains(f))
    }

    /// Row `i` chosen as a press with `mods` says: alone, one more (⌘ / Ctrl: or one less),
    /// or the range from the last one chosen (⇧).
    fn choose(&mut self, i: usize, mods: PressMods) {
        let Some(kind) = self.rows.get(i).map(|r| r.kind.clone()) else { return };
        let from =
            self.anchor.as_ref().and_then(|a| self.rows.iter().position(|r| same(&r.kind, a)));
        if mods.shift
            && let Some(from) = from
        {
            let (a, b) = if from <= i { (from, i) } else { (i, from) };
            self.marked = (a..=b).flat_map(|r| self.files_of(r)).collect();
        } else if mods.primary {
            let files = self.files_of(i);
            if self.is_marked(i) {
                for f in files {
                    self.marked.remove(&f);
                }
            } else {
                // The one chosen before counts too (it was chosen alone).
                if self.marked.is_empty()
                    && let Some(before) = self.selected_row()
                {
                    self.marked.extend(self.files_of(before));
                }
                self.marked.extend(files);
            }
            self.anchor = Some(kind.clone());
        } else {
            self.marked = self.files_of(i).into_iter().collect();
            self.anchor = Some(kind.clone());
        }
        self.selected = Some(kind);
    }

    /// The file chosen (its index).
    pub fn selected_file(&self) -> Option<usize> {
        match &self.selected {
            Some(RowKind::File { index, .. }) => Some(*index),
            _ => None,
        }
    }

    /// File `i` chosen for a right click: alone, unless it's among those chosen (the menu
    /// is then theirs).
    fn select_file(&mut self, i: usize) {
        self.selected = Some(RowKind::File { index: i, lit: Vec::new() });
        if !self.marked.contains(&i) {
            self.marked = HashSet::from([i]);
            self.anchor = self.selected.clone();
        }
    }

    fn selected_row(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|r| same(&r.kind, selected))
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
    }

    /// Folder `key` opened or closed.
    fn toggle(&mut self, key: &str) {
        if !self.collapsed.remove(key) {
            self.collapsed.insert(key.to_owned());
        }
        self.rebuild();
    }

    fn reveal(&mut self, i: usize) {
        if self.row_h <= 0.0 {
            return;
        }
        let top = i as f32 * self.row_h;
        let height = self.list.size.height;
        if top < self.scroll {
            self.scroll = top;
        } else if top + self.row_h > self.scroll + height {
            self.scroll = top + self.row_h - height;
        }
    }

    fn scale(&self) -> f32 {
        (self.row_h / 28.0).max(0.1)
    }
}

/// Two rows are the same one (a file by its index, a folder by its path).
fn same(a: &RowKind, b: &RowKind) -> bool {
    match (a, b) {
        (RowKind::File { index: x, .. }, RowKind::File { index: y, .. }) => x == y,
        (RowKind::Folder { key: x, .. }, RowKind::Folder { key: y, .. }) => x == y,
        _ => false,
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
fn name_color(state: ChangeState, p: &Palette) -> Rgba {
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
