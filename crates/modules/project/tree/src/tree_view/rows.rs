//! The project's rows as the shared tree shows them (`ui_components::tree_view`): the file
//! tree's visible rows ([`FileTree::rows`], worked out again only when they change) read where
//! they are, nothing copied but the few words a mark says, made once. The file tree keeps its
//! folds, so the source says which folders are open; a fold slides all the same.
//!
//! A row shows its entry's name (a file's cut in its middle, its extension kept), its icon
//! (a folder's by what it holds or its mark's tint; dimmed when not on disk or excluded), the
//! name's color by where a remote copy stands, the icon after it (a cloud, a conflict), and on
//! its right what the user or a module marked it as and its note — those yield to the name.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use icons::{IconId, Icons};
use kernel::Rgba;
use ui_components::list_view::{Decoration, Decorations, ListSource, Row, RowIcon};
use ui_components::tree_view::TreeSource;
use workspace::marks::{PathMark, PathMarks};
use workspace::{FileTree, Mark, NodeId, NodeKind};

use super::ProjectTreeStyle;

/// A sign of an entry that isn't on this disk (only remote), quieter (of the muted color).
const ABSENT_INK: f32 = 0.7;

/// The rows' marks kept at most: more (a huge tree scrolled through) starts again.
const MARKED_MOST: usize = 4096;

/// A row's label's alpha below the root, unless its mark colors it: a little quieter than the
/// root's (whole once chosen).
const QUIET: f32 = 0.86;

/// A row's mark, its own, found by the modules ([`Marking::path_mark`]).
pub(super) type RowMark = Option<(PathMark, bool, bool)>;

/// The rows' marks worked out, and what they were worked out from: the tree's root and the
/// dependencies' generation (the user's marks changing empties it).
#[derive(Debug, Default)]
struct MarkedRows {
    root: Option<PathBuf>,
    generation: u64,
    rows: HashMap<NodeId, RowMark>,
}

/// What the user marked in the project, and each row's mark as worked out: a node's path
/// never changes (an id is never reused for another entry), so it's kept while the tree, the
/// user's marks and the dependencies stay.
#[derive(Debug, Default)]
pub(super) struct Marking {
    pub(super) path_marks: RefCell<Option<Arc<PathMarks>>>,
    marked: RefCell<MarkedRows>,
}

impl Marking {
    /// What the user marked the project as (`None`: nothing).
    pub(super) fn set(&self, marks: Option<Arc<PathMarks>>) {
        let mut current = self.path_marks.borrow_mut();
        let same = match (current.as_ref(), marks.as_ref()) {
            (Some(was), Some(now)) => Arc::ptr_eq(was, now),
            (was, now) => was.is_none() && now.is_none(),
        };
        if !same {
            *current = marks;
            self.marked.borrow_mut().rows.clear();
        }
    }

    /// `id`'s mark, and whether it's its own (not a parent's): the user's, else a dependency
    /// folder's (`vendor`, `node_modules`, Composer's `vendor-dir`: a library, found by the
    /// modules, plan 74g) — the third says it's that one.
    pub(super) fn path_mark(&self, tree: &FileTree, id: NodeId) -> RowMark {
        // The user's marks changing empties it (`set`).
        let generation = kernel::paths::generation();
        let mut marked = self.marked.borrow_mut();
        let same =
            marked.root.as_deref() == Some(tree.root_path()) && marked.generation == generation;
        if !same || marked.rows.len() >= MARKED_MOST {
            marked.rows.clear();
            if marked.root.as_deref() != Some(tree.root_path()) {
                marked.root = Some(tree.root_path().to_path_buf());
            }
            marked.generation = generation;
        }
        *marked.rows.entry(id).or_insert_with(|| self.work_out(tree, id))
    }

    /// [`Self::path_mark`] worked out (the path built, the marks and dependencies asked).
    fn work_out(&self, tree: &FileTree, id: NodeId) -> RowMark {
        let path = tree.path(id);
        let relative =
            path.strip_prefix(tree.root_path()).ok()?.to_string_lossy().replace('\\', "/");
        let marks = self.path_marks.borrow();
        if let Some(marks) = marks.as_ref()
            && let Some(mark) = marks.of(&relative)
        {
            return Some((mark, marks.own(&relative).is_some(), false));
        }
        let own = kernel::paths::dependency_at(tree.root_path(), std::path::Path::new(&relative))?;
        Some((PathMark::Library, own, true))
    }
}

/// The words a mark says at the end of its row, made once.
#[derive(Debug)]
pub(super) struct MarkTexts {
    excluded: String,
    library: String,
    generated: String,
    found: String,
}

impl Default for MarkTexts {
    fn default() -> Self {
        Self {
            excluded: i18n::t("marks.tag_excluded"),
            library: i18n::t("marks.tag_library"),
            generated: i18n::t("marks.tag_generated"),
            found: i18n::t("marks.tag_library_found"),
        }
    }
}

impl MarkTexts {
    /// What a row's own mark says (`found`: by the modules, not marked: said so).
    fn of(&self, (mark, found): (PathMark, bool)) -> Option<&str> {
        match mark {
            _ if found => Some(&self.found),
            PathMark::Excluded => Some(&self.excluded),
            PathMark::Library => Some(&self.library),
            PathMark::Generated => Some(&self.generated),
            PathMark::Normal => None,
        }
    }
}

/// A file's icon and its color, by its name.
pub type FileIconOf<'a> = &'a dyn Fn(&str) -> (IconId, Rgba);

/// A folder's color by what it holds (`None`: the folders' own).
pub type FolderColor<'a> = &'a dyn Fn(&str) -> Option<Rgba>;

/// What a row's icons are drawn with (only while painting: elsewhere a row has none).
pub(super) type Look<'a> = (&'a Icons, FileIconOf<'a>, FolderColor<'a>);

/// The file tree's visible rows, as the shared tree reads them.
pub(super) struct FileRows<'a> {
    pub(super) tree: &'a FileTree,
    pub(super) marking: &'a Marking,
    pub(super) texts: &'a MarkTexts,
    pub(super) style: &'a ProjectTreeStyle,
    pub(super) look: Option<Look<'a>>,
}

/// The index of a row's note among its decorations (its mark's words the first).
pub(super) const NOTE: usize = 1;

impl FileRows<'_> {
    /// Entry `id`'s icon: a folder's by its name and what it holds, or its mark's tint (the
    /// plain folder then: a set's picture keeps its own colors); a file's by its name.
    fn icon(&self, id: NodeId, tint: Option<Rgba>) -> RowIcon<'_> {
        let Some((_, file_icon, folder_color)) = self.look else { return RowIcon::None };
        let name = self.tree.name(id);
        if self.tree.kind(id) == NodeKind::File {
            let (id, color) = file_icon(name);
            return RowIcon::Icon { id, color };
        }
        let name = if tint.is_some() { "" } else { name };
        let color = tint.or_else(|| folder_color(name)).unwrap_or(self.style.folder);
        RowIcon::Folder { name, color }
    }

    /// The icon after the name: where a remote project's copy stands.
    fn after(&self, mark: Mark, absent: bool) -> Option<(IconId, Rgba)> {
        let (icons, ..) = self.look?;
        let (name, tint) = mark_icon(self.style, mark, absent)?;
        Some((icons.id(name)?, tint))
    }
}

impl ListSource for FileRows<'_> {
    type Key = NodeId;

    fn generation(&self) -> u64 {
        self.tree.rows_version()
    }

    fn len(&self) -> usize {
        self.tree.rows().len()
    }

    fn key(&self, i: usize) -> NodeId {
        self.tree.rows().get(i).map_or(self.tree.root(), |r| r.id)
    }

    fn row(&self, i: usize) -> Row<'_> {
        let Some(row) = self.tree.rows().get(i) else { return Row::new("") };
        let (tree, s) = (self.tree, self.style);
        let id = row.id;
        // Not on disk yet (a remote project's, brought when opened): dimmed, a cloud after.
        let absent = tree.is_absent(id);
        let mark = tree.mark(id);
        // What the user marked it as: an excluded entry stays, faint.
        let marked = self.marking.path_mark(tree, id);
        let excluded = marked.is_some_and(|(m, ..)| m == PathMark::Excluded);
        let tint = marked.and_then(|(m, ..)| mark_tint(s, m));
        let folder_tinted = tree.kind(id) == NodeKind::Directory && tint.is_some();
        let color = match mark {
            _ if absent || excluded => Some(s.muted),
            Mark::None | Mark::Behind => None,
            Mark::Local => Some(s.local),
            Mark::Changed => Some(s.changed),
            Mark::Conflict => Some(s.error),
        };
        // On its right: what it's marked as (its own mark only), then its note.
        let tag = marked
            .filter(|(_, own, _)| *own)
            .and_then(|(m, _, found)| self.texts.of((m, found)))
            .map_or(Decoration::Empty, |text| Decoration::Tinted {
                text,
                color: tint.unwrap_or(s.muted),
            });
        let note = tree.note(id).map_or(Decoration::Empty, |note| Decoration::Tinted {
            text: &note.text,
            color: if note.warn { s.warning } else { s.muted },
        });
        Row::new(tree.name(id))
            .icon(self.icon(id, tint))
            .dimmed((absent || excluded) && !folder_tinted)
            .file_name(true)
            .after(self.after(mark, absent))
            .color(color)
            .quiet((color.is_none() && row.depth > 0).then_some(QUIET))
            .decorations(Decorations::of(&[tag, note]))
    }
}

impl TreeSource for FileRows<'_> {
    fn depth(&self, i: usize) -> usize {
        self.tree.rows().get(i).map_or(0, |r| usize::from(r.depth))
    }

    fn is_folder(&self, i: usize) -> bool {
        self.tree.rows().get(i).is_some_and(|r| self.tree.kind(r.id) == NodeKind::Directory)
    }

    /// The file tree keeps the folds.
    fn open(&self, i: usize) -> Option<bool> {
        let row = self.tree.rows().get(i)?;
        (self.tree.kind(row.id) == NodeKind::Directory).then(|| self.tree.is_expanded(row.id))
    }
}

/// The folder's color for a mark (`None`: as any other).
fn mark_tint(s: &ProjectTreeStyle, mark: PathMark) -> Option<Rgba> {
    match mark {
        PathMark::Excluded => Some(s.warning),
        PathMark::Library => Some(s.folder.with_alpha(s.folder.a * 0.55)),
        PathMark::Generated => Some(s.muted),
        PathMark::Normal => None,
    }
}

/// Where a remote project's copy stands: the icon after the name and its tint.
fn mark_icon(s: &ProjectTreeStyle, mark: Mark, absent: bool) -> Option<(&'static str, Rgba)> {
    match mark {
        _ if absent => Some(("cloud", s.muted.with_alpha(ABSENT_INK))),
        Mark::None => None,
        Mark::Local => Some(("plus", s.local)),
        Mark::Changed => Some(("arrow-up", s.changed)),
        Mark::Behind => Some(("arrow-down", s.behind)),
        Mark::Conflict => Some(("alert", s.error)),
    }
}
