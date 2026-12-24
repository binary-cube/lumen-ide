//! The tree drawn: its header (the count, the search, its buttons), then the shared tree
//! over its rows (their icons and colors given only here).

use super::*;
use crate::ds::Pen;
use crate::ds::ScenePen;
use crate::ds::type_scale;

impl FilesTree {
    /// The tree in `area`: the count with the buttons (Tree / List, Expand / Collapse All),
    /// the search, the rows in view. `focused`: it has the keys (the row chosen lit);
    /// `queries`: the project's (the files' icons by language).
    pub fn paint(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (area, focused): (Rect, bool),
        queries: Option<&dyn workbench_model::ProjectQueries>,
    ) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        let layer = scene.push_layer(Some(area));
        let row = self.head_row.map_or(HEADER_H, |h| h.row);
        let header = Rect::new((area.min_x(), area.min_y()), (area.size.width, px(row)));
        let (count_end, buttons_left) =
            self.paint_header(&mut Pen { layer, text, icons, ds }, header);
        // In one row between the count and the buttons when there's room; else under them.
        let in_row =
            self.head_row.filter(|_| buttons_left - count_end - px(20.0) >= px(ROW_SEARCH_MIN));
        self.in_row = in_row.is_some();
        let field = match in_row {
            Some(_) => Rect::new(
                (
                    count_end + px(12.0),
                    (header.min_y() + (header.size.height - px(SEARCH_H)) / 2.0).round(),
                ),
                (buttons_left - px(8.0) - (count_end + px(12.0)), px(SEARCH_H)),
            ),
            None => Rect::new(
                (area.min_x() + px(10.0), header.max_y()),
                ((area.size.width - px(20.0)).max(0.0), px(SEARCH_H)),
            ),
        };
        let placeholder = t("changed_files.search");
        // Its caret only while the tree has the keys and they're the search's.
        let focus = focused && self.searching;
        self.query.paint(&mut Pen { layer, text, icons, ds }, (field, focus), &placeholder);
        self.hits.push((field, Hit::Search));
        let top = match (in_row, self.head_row) {
            (Some(head), _) => area.min_y() + px(head.total) + px(6.0),
            _ => field.max_y() + px(6.0),
        };
        let list = Rect::new((area.min_x(), top), (area.size.width, (area.max_y() - top).max(0.0)));
        self.list = list;
        if self.rows.is_empty() {
            let message = if self.files.is_empty() {
                t("changed_files.none")
            } else {
                t("changed_files.no_match")
            };
            let font = ds.ui_font(type_scale::FIELD);
            let shaped = text.shape_line(&message, &font);
            let base = ds::optical_baseline(list.min_y(), px(crate::list_view::ROW_HEIGHT), &font);
            draw_text(layer, (&shaped, (list.min_x() + px(18.0), base), p.text_muted));
            return;
        }
        self.icons.borrow_mut().stamp(icons);
        // The rows have the keys while the tree does and its search doesn't.
        self.nodes.list_mut().cursor_mut().follow_focus(focused && !self.searching);
        let source = ChangedRows {
            rows: &self.rows,
            keys: &self.keys,
            texts: &self.texts,
            files: &self.files,
            flat: self.flat,
            generation: self.generation,
            look: Some((RowLook { icons, palette: p }, &self.icons, queries)),
        };
        let mut pen = ScenePen { scene, text, icons, ds };
        self.nodes.paint(&mut pen, (list, &source));
    }

    /// "64 files changed", then on the right: Expand All, Collapse All, Tree / List. Where
    /// the count ends and the buttons begin.
    pub(super) fn paint_header(&mut self, pen: &mut Pen<'_, '_>, header: Rect) -> (f32, f32) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let small = ds.ui_font(type_scale::SECONDARY).with_weight(Font::SEMIBOLD);
        let count = tr!("changed_files.changed", count = self.files.len());
        let shaped = pen.text.shape_line(&count, &small);
        draw_text(
            pen.layer,
            (
                &shaped,
                (
                    header.min_x() + px(16.0),
                    ds::optical_baseline(header.min_y(), header.size.height, &small),
                ),
                p.text_muted,
            ),
        );
        let size = px(ds::button_size::COMPACT);
        let mid = header.min_y() + header.size.height / 2.0;
        let mut right = header.max_x() - px(10.0);
        let mode_icon = if self.flat { "folder" } else { "rows" };
        for (hit, icon) in [
            (Hit::Mode, mode_icon),
            (Hit::CollapseAll, "chevrons-collapse"),
            (Hit::ExpandAll, "chevrons-expand"),
        ] {
            if self.flat && hit != Hit::Mode {
                continue;
            }
            let r = Rect::new((right - size, (mid - size / 2.0).round()), (size, size));
            let spec = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                .icon(icon)
                .rest_tone(ds::Tone::Neutral)
                .hovered(self.hover == Some(hit));
            ds::button(pen, r, spec);
            self.hits.push((r, hit));
            right = r.min_x() - px(2.0);
        }
        (header.min_x() + px(16.0) + shaped.width, right)
    }

    /// At the last paint its head was in one row ([`Self::head_row`], room for the search).
    pub fn head_in_row(&self) -> bool {
        self.in_row
    }
}
