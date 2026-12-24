//! The file's outline as the shared tree draws it: the declarations as rows (their kind's
//! letter, their label in the code font, what's written on them after it), the one at the
//! cursor in the accent. The rows scroll with the panel's sections above them: the panel
//! keeps one offset and one bar for the whole, and gives the rows their part of it.

use ui_components::ds::ScenePen;
use ui_components::list_view::{ListLook, ListSource, Row, RowIcon};
use ui_components::tree_view::{TreeSource, TreeView};

use crate::views::panel::{Node, Sheet, StructurePanel, muted_line, section};
use crate::*;

/// A row's height, the room between two rows' highlights included (logical pixels).
pub(crate) const ROW_H: f32 = 27.0;
/// The room between two rows' highlights (logical pixels).
const ROW_GAP: f32 = 1.0;
/// The room between the panel's edge and the rows' area (logical pixels): their highlights
/// line up with the sections' cards.
const ROWS_INSET: f32 = 4.0;
/// The room after the outline, before what follows it (logical pixels).
const SECTION_GAP: f32 = 18.0;

/// The outline's tree: its rows chosen, hovered, moved through with the keys.
#[derive(Debug)]
pub(crate) struct Outline(pub(crate) TreeView<usize>);

impl Default for Outline {
    fn default() -> Self {
        Self(TreeView::new(look()))
    }
}

/// How the outline's rows look: a little shorter than a files tree's, a hairline apart, no
/// scrollbar of their own (the panel's covers them with its sections); a declaration holding
/// others (a class) folds only by its chevron, a click on its row showing it in the editor.
pub(crate) fn look() -> ListLook {
    ListLook {
        row_height: ROW_H,
        row_gap: Some(ROW_GAP),
        bar_by_owner: true,
        fold_by_chevron: true,
        ..ListLook::default()
    }
}

/// The tree's source: the declarations, by their place in the outline.
pub(crate) struct OutlineRows<'a> {
    pub(crate) nodes: &'a [Node],
    pub(crate) generation: u64,
    pub(crate) colors: (Rgba, Rgba),
}

impl ListSource for OutlineRows<'_> {
    type Key = usize;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.nodes.len()
    }

    fn key(&self, i: usize) -> usize {
        i
    }

    fn row(&self, i: usize) -> Row<'_> {
        let Some(node) = self.nodes.get(i) else { return Row::new("") };
        let (accent, muted) = self.colors;
        let glyph = if node.active { accent } else { muted };
        let mut row = Row::new(&node.label)
            .icon(RowIcon::Glyph { text: node.glyph, color: glyph })
            .code(true)
            .current(node.active)
            .muted(node.private);
        row.detail = node.note.as_deref();
        row
    }
}

impl TreeSource for OutlineRows<'_> {
    fn depth(&self, i: usize) -> usize {
        self.nodes.get(i).map_or(0, |n| n.depth)
    }

    /// A declaration holding others (a class and its members): the next one is deeper.
    fn is_folder(&self, i: usize) -> bool {
        let depth = self.depth(i);
        self.nodes.get(i + 1).is_some_and(|n| n.depth > depth)
    }
}

impl StructurePanel {
    /// "File structure": its title, then the rows from `y` down (their part of the panel's
    /// offset given to the tree); returns the `y` below them and the lit row's rect.
    pub(crate) fn paint_outline(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (s, top): (&Sheet<'_>, f32),
        mut y: f32,
    ) -> (f32, Option<Rect>) {
        let (icons, ctx) = (pen.icons, pen.ds);
        let (b, px) = (self.bounds, |v: f32| ctx.px(v));
        y += px(SECTION_GAP);
        let layer = pen.scene.push_layer(Some(b));
        let mut title = ds::Pen { layer, text: pen.text, icons, ds: ctx };
        y = section(&mut title, (s.x0, y), &s.titles[3]);
        self.outline_at = y - top;
        if self.nodes.is_empty() {
            self.outline_area = Rect::default();
            return (muted_line(&mut title, (s.x0, y), &t("structure.empty")), None);
        }
        // The rows' area: from where they start (or the panel's top, once scrolled past it)
        // to the panel's bottom; scrolled by what the panel's offset leaves past the sections.
        let from = y.max(b.min_y());
        self.outline_area = Rect::new(
            (b.min_x() + px(ROWS_INSET), from),
            (b.size.width - 2.0 * px(ROWS_INSET), (b.max_y() - from).max(0.0)),
        );
        self.outline.0.list_mut().scroll_to((b.min_y() - y).max(0.0));
        let lit = self.lit_row();
        let colors = (ctx.palette.accent, ctx.palette.text_muted);
        let Self { outline, nodes, outline_generation, outline_area, .. } = self;
        let source = OutlineRows { nodes, generation: *outline_generation, colors };
        outline.0.paint(pen, (*outline_area, &source));
        let pitch = (ROW_H * ctx.scale).round();
        let lit = lit.and_then(|i| outline.0.place(&i, &source));
        let lit = lit.map(|n| {
            Rect::new((b.min_x(), y + n as f32 * pitch), (b.size.width, pitch - px(ROW_GAP)))
        });
        (y + outline.0.list().content_height(), lit)
    }
}

impl StructurePanel {
    /// The outline made anew: the declarations folded before folded again (found by name and
    /// level, as the row chosen is), the rest open.
    pub(crate) fn fold_again(&mut self) {
        self.outline.0.unfold_all();
        if self.folded.is_empty() {
            return;
        }
        let source = self.rows_for_folds();
        let folded: Vec<usize> = (0..self.nodes.len())
            .filter(|&i| source.is_folder(i))
            .filter(|&i| self.folded.contains(&fold_key(&self.nodes[i])))
            .collect();
        for i in folded {
            self.outline.0.set_folded(i, true);
        }
    }

    /// Row `i` folded or opened by the tree (a chevron, → / ←): kept by its name and level.
    pub(crate) fn note_fold(&mut self, i: usize) {
        let Some(node) = self.nodes.get(i) else { return };
        let key = fold_key(node);
        match self.outline.0.is_folded(&i) {
            true => self.folded.insert(key),
            false => self.folded.remove(&key),
        };
    }

    /// The declarations holding row `i` opened, so it shows (the one at the cursor).
    pub(crate) fn open_to(&mut self, i: usize) {
        let Some(mut depth) = self.nodes.get(i).map(|n| n.depth) else { return };
        for j in (0..i).rev() {
            if depth == 0 {
                break;
            }
            if self.nodes[j].depth < depth {
                depth = self.nodes[j].depth;
                if self.outline.0.is_folded(&j) {
                    self.outline.0.set_folded(j, false);
                    self.folded.remove(&fold_key(&self.nodes[j]));
                }
            }
        }
    }

    /// The rows as the folds see them (colors aside).
    fn rows_for_folds(&self) -> OutlineRows<'_> {
        let none = (Rgba::TRANSPARENT, Rgba::TRANSPARENT);
        OutlineRows { nodes: &self.nodes, generation: self.outline_generation, colors: none }
    }
}

/// What a fold is kept by: the declaration's name and level (its place changes as the file
/// is edited above it).
pub(crate) fn fold_key(node: &Node) -> (String, usize) {
    (node.label.clone(), node.depth)
}
