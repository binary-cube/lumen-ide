//! The branches pane's rows as the shared tree shows them (`ui_components::tree_view`): the
//! panel's rows ([`crate::branches::rows`], made again only when the references, a fold or
//! its filter change) read where they are; the texts they share (All, HEAD's line, each
//! branch's arrows) made with them, never per frame. The panel keeps its folds, so a fold
//! slides as the tree's own do.

use ui_components::list_view::{
    Decoration, Decorations, ListLook, ListSource, NARROW_INDENT, ROOMY_ROW_HEIGHT, Row, RowIcon,
    RowLook,
};
use ui_components::tree_view::{Preset, TreePreset, TreeSource, TreeView};
use version_control::{RefKind, SyncState};

use crate::branches::{BranchItem, BranchRow};

/// A row's identity: All, HEAD, a section or folder (its key), a reference (its full name).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum BranchKey {
    All,
    Head,
    Group(String),
    Ref(String),
}

/// The texts the rows show beside their own, made when the rows are: All, HEAD's line (the
/// branch checked out), each row's commits to push (`↗1`) and to pull (`↙2`), empty when none.
#[derive(Debug, Default)]
pub(super) struct BranchTexts {
    pub(super) all: String,
    pub(super) head: String,
    pub(super) arrows: Vec<[String; 2]>,
}

impl BranchTexts {
    /// For `rows`, against the branches' `states`, `current` checked out.
    pub(super) fn of(rows: &[BranchRow], states: &[SyncState], current: Option<&str>) -> Self {
        let arrows = rows
            .iter()
            .map(|row| {
                let BranchItem::Ref { name, kind: RefKind::Branch, .. } = &row.item else {
                    return Default::default();
                };
                let Some(state) = states.iter().find(|s| s.branch == *name) else {
                    return Default::default();
                };
                let count = |n: usize, arrow: &str| {
                    if n > 0 { format!("{arrow}{n}") } else { String::new() }
                };
                [count(state.ahead, "↗"), count(state.behind, "↙")]
            })
            .collect();
        Self {
            all: i18n::t("git.branches_all"),
            head: i18n::tr!("git.branches_head", name = current.unwrap_or("HEAD")),
            arrows,
        }
    }
}

/// The panel's rows, as the shared tree reads them.
pub(super) struct BranchNodes<'a> {
    pub(super) rows: &'a [BranchRow],
    pub(super) texts: &'a BranchTexts,
    /// The references the log shows (lit; none: All).
    pub(super) shown: &'a [String],
    /// The branch checked out.
    pub(super) current: Option<&'a str>,
    pub(super) look: Option<RowLook<'a>>,
    pub(super) generation: u64,
}

impl BranchNodes<'_> {
    /// A row's icon in its color (none before painting).
    fn icon(&self, name: &str, accent: bool) -> RowIcon<'static> {
        self.look.map_or(RowIcon::None, |look| look.icon_toned(name, accent))
    }

    /// A branch's arrows, rightmost first (to pull, then to push), each in its column.
    fn arrows(&self, i: usize) -> Decorations<'_> {
        let Some([ahead, behind]) = self.texts.arrows.get(i) else { return Decorations::NONE };
        let (accent, modified) =
            self.look.map_or_else(Default::default, |l| (l.palette.accent, l.palette.vcs_modified));
        Decorations::of(&[tinted(behind, modified), tinted(ahead, accent)])
    }
}

/// `text` in `color`, or nothing (its column kept).
fn tinted(text: &str, color: kernel::Rgba) -> Decoration<'_> {
    if text.is_empty() { Decoration::Empty } else { Decoration::Tinted { text, color } }
}

impl ListSource for BranchNodes<'_> {
    type Key = BranchKey;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, i: usize) -> BranchKey {
        match self.rows.get(i).map(|r| &r.item) {
            Some(BranchItem::Head) => BranchKey::Head,
            Some(BranchItem::Group { key, .. }) => BranchKey::Group(key.clone()),
            Some(BranchItem::Ref { name, .. }) => BranchKey::Ref(name.clone()),
            Some(BranchItem::All) | None => BranchKey::All,
        }
    }

    /// Compared in place: painting asks it of every row shown.
    fn is_key(&self, i: usize, key: &BranchKey) -> bool {
        match (self.rows.get(i).map(|r| &r.item), key) {
            (Some(BranchItem::Head), BranchKey::Head) => true,
            (Some(BranchItem::Group { key: k, .. }), BranchKey::Group(g)) => k == g,
            (Some(BranchItem::Ref { name, .. }), BranchKey::Ref(r)) => name == r,
            (Some(BranchItem::All) | None, BranchKey::All) => true,
            _ => false,
        }
    }

    fn row(&self, i: usize) -> Row<'_> {
        let Some(row) = self.rows.get(i) else { return Row::new("") };
        let lit = |name: &str| self.shown.iter().any(|r| r == name);
        match &row.item {
            BranchItem::All => {
                Row::new(&self.texts.all).icon(self.icon("graph", false)).lit(self.shown.is_empty())
            }
            BranchItem::Head => {
                Row::new(&self.texts.head).icon(self.icon("crosshair", true)).lit(lit("HEAD"))
            }
            // A section strong; a folder of branches plain.
            BranchItem::Group { label, .. } => Row::new(label).strong(row.depth == 0),
            BranchItem::Ref { name, label, kind } => {
                let current = *kind == RefKind::Branch && self.current == Some(name.as_str());
                let glyph = if *kind == RefKind::Tag { "tag" } else { "git-branch" };
                Row::new(label)
                    .icon(self.icon(glyph, current))
                    .strong(current)
                    .lit(lit(name))
                    .decorations(self.arrows(i))
            }
        }
    }
}

impl TreeSource for BranchNodes<'_> {
    fn depth(&self, i: usize) -> usize {
        self.rows.get(i).map_or(0, |r| r.depth)
    }

    fn is_folder(&self, i: usize) -> bool {
        matches!(self.rows.get(i).map(|r| &r.item), Some(BranchItem::Group { .. }))
    }

    /// The panel keeps its folds.
    fn open(&self, i: usize) -> Option<bool> {
        match self.rows.get(i).map(|r| &r.item) {
            Some(BranchItem::Group { expanded, .. }) => Some(*expanded),
            _ => None,
        }
    }
}

/// How the pane's tree is made: rows 30 high, 14 a level.
pub(super) struct BranchLook;

impl TreePreset<BranchKey> for BranchLook {
    fn made() -> TreeView<BranchKey> {
        TreeView::new(ListLook {
            row_height: ROOMY_ROW_HEIGHT,
            indent: NARROW_INDENT,
            ..ListLook::default()
        })
    }
}

/// The pane's tree.
pub(super) type BranchTree = Preset<BranchKey, BranchLook>;
