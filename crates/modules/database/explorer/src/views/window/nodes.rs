//! The window's rows as the shared tree shows them (`ui_components::tree_view`): the tree's
//! rows ([`crate::tree::Row`], made again only when something changed) read where they are,
//! nothing copied but the few texts every row shares. The tree of sources keeps its folds and
//! its filter (a folder named like the filter shows all it holds), so the source says which
//! rows are open and lists only what they show; a fold slides all the same.
//!
//! A click chooses a row (its chevron folds it), a double click acts on it; the keys move
//! through the rows as in every tree (→ opens or goes in, ← closes or goes up — filtering,
//! every row shows open: up —, ↵ acts). The window's choice ([`DatabaseWindow::selected`]) is
//! given to the tree when it changed (its row, or the nearest shown).

use i18n::t;
use kernel::{Point, Rect};
use ui_components::ds::Tone;
use ui_components::list_view::RowLook;
use ui_components::list_view::{Decoration, Decorations, ListEvent, ListLook, ListSource};
use ui_components::list_view::{Row as ShownRow, RowIcon};
use ui_components::tree_view::{TreeSource, TreeView};

use super::DatabaseWindow;
use super::paint::{icon_of, link_color};
use crate::tree::{NodeKey, Row, RowKind, SourceTree};

/// The texts every row shares, made once with the window.
#[derive(Debug)]
pub(super) struct NodeTexts {
    transaction: String,
    production: String,
}

impl Default for NodeTexts {
    fn default() -> Self {
        Self {
            transaction: t("datasources.badge_tx"),
            production: t("datasources.badge_production"),
        }
    }
}

/// The tree's rows shown, as the shared tree reads them.
pub(super) struct NodeRows<'a> {
    pub(super) tree: &'a SourceTree,
    pub(super) rows: &'a [Row],
    pub(super) texts: &'a NodeTexts,
    pub(super) look: Option<RowLook<'a>>,
    /// The rows' generation (one more each time they're made again).
    pub(super) generation: u64,
}

impl NodeRows<'_> {
    /// Row `row`'s icon, its color and its session's dot; its color's mark.
    fn drawn(&self, row: &Row) -> (RowIcon<'static>, Option<kernel::Rgba>) {
        let Some(RowLook { icons, palette: p }) = self.look else { return (RowIcon::None, None) };
        let source = row.key.source().and_then(|id| self.tree.source(id));
        let source_icon =
            source.map_or(("database", database::IconTone::Neutral), |s| (s.icon, s.tone));
        let (icon, color) = icon_of(row, source_icon, p);
        // A folder's or a source's color: its icon in it, and a mark at the row's start.
        let mark = row.color.and_then(|c| ui_components::tag_colors::named(&c.name(), p));
        let icon = RowIcon::Icon { id: icons.id_or_file(icon), color: mark.unwrap_or(color) };
        (icon, mark)
    }
}

impl ListSource for NodeRows<'_> {
    type Key = NodeKey;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, i: usize) -> NodeKey {
        // Past the rows (never asked): the project's notice.
        self.rows.get(i).map_or(NodeKey::Notice(database::Scope::Project), |r| r.key.clone())
    }

    /// Compared in place: painting asks it of every row shown.
    fn is_key(&self, i: usize, key: &NodeKey) -> bool {
        match self.rows.get(i) {
            Some(row) => row.key == *key,
            None => *key == NodeKey::Notice(database::Scope::Project),
        }
    }

    fn row(&self, i: usize) -> ShownRow<'_> {
        let Some(row) = self.rows.get(i) else { return ShownRow::new("") };
        let (icon, mark) = self.drawn(row);
        let palette = self.look.map(|l| l.palette);
        let color = palette.and_then(|p| match row.kind {
            RowKind::Error => Some(p.danger),
            RowKind::Loading | RowKind::Hint | RowKind::Folder | RowKind::Source => None,
            _ => Some(p.text.with_alpha(LEAF_ALPHA)),
        });
        let dot = palette.and_then(|p| link_color(row.marks.link, p));
        let shown = ShownRow::new(&row.label)
            .icon(icon)
            .mark(mark)
            .icon_dot(dot)
            .color(color)
            .strong(matches!(row.kind, RowKind::Source | RowKind::Folder))
            .muted(matches!(row.kind, RowKind::Loading | RowKind::Hint))
            .decorations(decorations(row, self.texts));
        if row.detail.is_empty() { shown } else { shown.detail(&row.detail) }
    }
}

/// A row's decorations, rightmost first, each in its own column whether a row has it or not
/// (PROD lines up from row to row): its count, a console's transaction open on it, production.
fn decorations<'a>(row: &Row, texts: &'a NodeTexts) -> Decorations<'a> {
    let marks = &row.marks;
    let transaction = Decoration::Badge { text: &texts.transaction, tone: Tone::Warning };
    let production = Decoration::Badge { text: &texts.production, tone: Tone::Danger };
    Decorations::of(&[
        row.count.map_or(Decoration::Empty, Decoration::Count),
        if marks.transaction { transaction } else { Decoration::Empty },
        if marks.production { production } else { Decoration::Empty },
    ])
}

impl TreeSource for NodeRows<'_> {
    fn depth(&self, i: usize) -> usize {
        self.rows.get(i).map_or(0, |r| usize::from(r.depth))
    }

    fn is_folder(&self, i: usize) -> bool {
        self.rows.get(i).is_some_and(|r| r.expandable)
    }

    /// The tree of sources keeps the folds.
    fn open(&self, i: usize) -> Option<bool> {
        let row = self.rows.get(i)?;
        row.expandable.then_some(row.expanded)
    }
}

/// A label's alpha on the rows under a source (its databases, tables, columns…): a little
/// quieter than the folders' and sources'.
const LEAF_ALPHA: f32 = 0.86;

/// The window's tree: a folder folded only by its chevron (a click on it chooses it), the
/// details of rows next to each other in one column, its folds the tree of sources'.
pub(super) fn tree_view() -> TreeView<NodeKey> {
    TreeView::new(ListLook {
        row_height: super::ROW_HEIGHT,
        fold_by_chevron: true,
        aligned_details: true,
        ..Default::default()
    })
}

impl DatabaseWindow {
    /// `f` with the shared tree and the rows (no icons: those are drawn only by the paint),
    /// the window's choice given to it first.
    pub(super) fn with_nodes<R>(
        &mut self,
        f: impl FnOnce(&mut TreeView<NodeKey>, &NodeRows<'_>) -> R,
    ) -> R {
        self.refresh_rows();
        self.sync_choice();
        let source = NodeRows {
            tree: &self.tree,
            rows: &self.rows,
            texts: &self.texts,
            look: None,
            generation: self.generation,
        };
        f(&mut self.nodes, &source)
    }

    /// The window's choice given to the tree, when it or the rows changed since: its row, or
    /// the nearest shown (a node closed or filtered out over it); none, none.
    pub(super) fn sync_choice(&mut self) {
        let Some(selected) = &self.selected else {
            if self.nodes.list().chosen().is_some() {
                self.nodes.list_mut().cursor_mut().forget();
            }
            self.synced = None;
            return;
        };
        if matches!(&self.synced, Some((g, k)) if *g == self.generation && k == selected) {
            return;
        }
        self.synced = Some((self.generation, selected.clone()));
        let Some(at) = crate::tree::nearest(&self.rows, selected) else {
            self.nodes.list_mut().cursor_mut().forget();
            return;
        };
        let key = &self.rows[at].key;
        if self.nodes.list().chosen() != Some(key) {
            self.nodes.list_mut().choose(key.clone());
        }
    }

    /// A press on the rows at `p` (a row, its bar; `clicks` 2: the row acted on): `true` if
    /// they took it.
    pub(super) fn press_nodes(&mut self, p: Point, clicks: u32) -> bool {
        if !self.list.contains(p) {
            return false;
        }
        self.nodes_held = self.with_nodes(|tree, source| tree.press(p, source));
        if clicks == 2
            && let Some(key) = self.with_nodes(|tree, source| tree.key_at(p, source))
            && !self.on_chevron_of(p)
        {
            self.selected = Some(key.clone());
            self.activate(&key);
        }
        self.nodes_held
    }

    /// `p` on a folder's chevron, left of its icon (a double click there only folds).
    fn on_chevron_of(&self, p: Point) -> bool {
        let list = self.nodes.list();
        let Some(&(_, n)) = list.drawn().iter().find(|(r, _)| r.contains(p)) else {
            return false;
        };
        let folder = self.rows.get(n).is_some_and(|r| r.expandable);
        folder && self.icon_rect(n).is_some_and(|icon| p.x < icon.min_x())
    }

    /// Where row `n`'s icon was drawn last (the tree of sources keeps the folds: every row it
    /// makes is shown, in its order).
    pub(super) fn icon_rect(&self, n: usize) -> Option<Rect> {
        self.nodes.list().icons_drawn().iter().find(|(_, m)| *m == n).map(|(r, _)| *r)
    }

    /// The mouse released on the rows: a click's choice or fold. `None` if it isn't theirs.
    pub(super) fn release_nodes(&mut self) -> Option<bool> {
        if !std::mem::take(&mut self.nodes_held) {
            return None;
        }
        let released = self.with_nodes(|tree, source| tree.release(source));
        if let Some(event) = released.event {
            self.act(event, false);
        }
        Some(released.held)
    }

    /// What the tree says happened, done (`keys`: by a key, else by the mouse): a row chosen,
    /// a folder folded (what it shows read), a row acted on (↵; a click only chooses it).
    pub(super) fn act(&mut self, event: ListEvent<NodeKey>, keys: bool) {
        match event {
            ListEvent::Chosen(key) => self.selected = Some(key),
            ListEvent::Opened(key) if keys => {
                self.selected = Some(key.clone());
                self.activate(&key);
            }
            ListEvent::Opened(key) => self.selected = Some(key),
            ListEvent::Toggled(key) => {
                self.selected = Some(key.clone());
                self.toggle(&key);
            }
            ListEvent::Dropped { .. }
            | ListEvent::Renamed { .. }
            | ListEvent::Created { .. }
            | ListEvent::Checked(_) => {}
        }
    }

    /// The node under `p`, as drawn last.
    pub(super) fn key_at(&mut self, p: Point) -> Option<NodeKey> {
        if !self.list.contains(p) {
            return None;
        }
        self.with_nodes(|tree, source| tree.key_at(p, source))
    }
}
