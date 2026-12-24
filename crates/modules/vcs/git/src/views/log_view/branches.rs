//! The branches pane: its head (the filter field), its rows (a local branch with its
//! commits to push and to pull), painted and chosen.

use super::branch_rows::BranchNodes;
use super::filters::Field;
use super::*;
use ui_components::ds::space;
use ui_components::ds::{Pen, ScenePen};
use ui_components::list_view::ListSource;

/// The room above the pane's first row (logical pixels).
const TOP_PAD: f32 = 6.0;
/// The branches' head (logical pixels).
const HEAD_H: f32 = 28.0;

impl LogView {
    /// Where the panel's rows are.
    pub(super) fn branch_list(&self) -> Rect {
        let s = self.scale.max(0.1);
        let top = (TOP_PAD * s).round();
        let a = self.branches;
        Rect::new((a.min_x(), a.min_y() + top), (a.size.width, (a.size.height - top).max(0.0)))
    }

    /// The pane's head in `head` (over its rows, as the filter bar is over the commits, as
    /// tall): the field filtering the branches on its first line, the line under it.
    pub(super) fn paint_branches_head(&mut self, pen: &mut Pen<'_, '_>, head: Rect) {
        let Pen { layer, text, icons, ds } = pen.lend();
        let px = |v: f32| ds.px(v);
        let h = px(HEAD_H);
        let field = Rect::new(
            (
                head.min_x() + px(space::SM),
                (head.min_y() + (px(super::filter_bar::BAR_H) - h) / 2.0).round(),
            ),
            ((head.size.width - px(space::LG)).max(0.0), h),
        );
        let mut pen = ui_components::ds::Pen { layer, text, icons, ds };
        self.paint_search_field(&mut pen, field, Field::Branches);
    }

    /// The branches panel: All, HEAD, the sections with their folders, drawn by the shared
    /// tree ([`super::branch_rows`]); the branches the log shows lit, the one clicked chosen;
    /// a local branch's arrows (`↗1`: to push, `↙2`: to pull) on its right. Then the view's
    /// hits on them (its clicks and menus are its own).
    pub(super) fn paint_branches(&mut self, pen: &mut ScenePen<'_, '_>) {
        let area = self.branch_list();
        let current = self.sync.as_ref().map(|s| s.branch.as_str());
        let source = BranchNodes {
            rows: &self.branch_rows,
            texts: &self.branch_texts,
            shown: &self.filter.references,
            current,
            look: Some(ui_components::list_view::RowLook {
                icons: pen.icons,
                palette: pen.ds.palette,
            }),
            generation: self.branch_generation,
        };
        let chosen = self.branch_selected.map(|i| source.key(i));
        match chosen {
            Some(key) if self.branch_tree.list().chosen() != Some(&key) => {
                self.branch_tree.list_mut().choose(key);
            }
            None => self.branch_tree.list_mut().cursor_mut().forget(),
            Some(_) => {}
        }
        self.branch_tree.paint(pen, (area, &source));
        // The panel keeps its folds: every row it made is shown, in its order.
        let list = self.branch_tree.list();
        self.hits.extend(list.drawn().iter().map(|&(r, n)| (r, Hit::Branch(n))));
        // A branch's arrows, one hit (only the rows in view: drawn in their order).
        let mut arrows: Option<(Rect, usize)> = None;
        for &(r, n, _) in list.decorations_drawn() {
            match &mut arrows {
                Some((span, m)) if *m == n => *span = span.union(&r),
                _ => {
                    self.hits.extend(arrows.map(|(span, m)| (span, Hit::BranchSync(m))));
                    arrows = Some((r, n));
                }
            }
        }
        self.hits.extend(arrows.map(|(span, m)| (span, Hit::BranchSync(m))));
    }
}
