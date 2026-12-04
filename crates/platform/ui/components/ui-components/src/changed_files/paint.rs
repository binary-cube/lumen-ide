//! The tree drawn: its header (the count, the search), its rows (folders, files and their states), what is under the mouse.

use super::*;
use crate::ds::Pen;
use crate::ds::ScenePen;

impl FilesTree {
    /// The tree in `area`: the count with the buttons (Tree / List, Expand / Collapse All),
    /// the search, the rows in view. `focused`: it has the keys (the row chosen lit);
    /// `queries`: the project's (the files' icons by language).
    /// In `area`; `focused`: it has the keyboard.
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
        let layout = EntryLayout::new(ds.scale, 28.0, 16.0);
        self.row_h = layout.row_height;
        let max = (self.rows.len() as f32 * layout.row_height - list.size.height).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
        if self.rows.is_empty() {
            let message = if self.files.is_empty() {
                t("changed_files.none")
            } else {
                t("changed_files.no_match")
            };
            let shaped = text.shape_line(&message, &ds.ui_font(-0.5));
            let base = ds::optical_baseline(list.min_y(), layout.row_height, &ds.ui_font(-0.5));
            draw_text(layer, (&shaped, (list.min_x() + px(18.0), base), p.text_muted));
            return;
        }
        let rows_layer = scene.push_layer(Some(list));
        self.icons.stamp(icons);
        let font = ds.ui_font(0.0);
        let small = ds.ui_font(-1.5);
        let chosen = self.selected_row();
        let range = TreeList::new(layout.row_height, self.rows.len())
            .visible(self.scroll, list.size.height);
        for i in range {
            let top = (list.min_y() + i as f32 * layout.row_height - self.scroll).round();
            let pill = layout.pill(list, top);
            if chosen == Some(i) || (!self.marked.is_empty() && self.is_marked(i)) {
                let color = if focused {
                    p.tree_selection
                } else {
                    p.tree_selection.with_alpha(p.tree_selection.a * 0.6)
                };
                tree::highlight(rows_layer, pill, (color, layout.pill_radius()));
            } else if self.hover == Some(Hit::Row(i)) {
                tree::highlight(rows_layer, pill, (p.tree_hover, layout.pill_radius()));
            }
            if let Some(hit) = pill.intersect(&list) {
                self.hits.push((hit, Hit::Row(i)));
            }
            let row = self.rows[i].clone();
            let left = list.min_x();
            layout.guides(rows_layer, (left, row.depth), (top, p.indent_guide));
            let x = layout.x(left, row.depth);
            let baseline = ds::optical_baseline(top, layout.row_height, &font);
            let right = pill.max_x() - px(8.0);
            let (name, expanded) = match &row.kind {
                RowKind::Folder { label, expanded, .. } => (label.as_str(), Some(*expanded)),
                RowKind::File { index, .. } => {
                    let path = self.files[*index].path.as_str();
                    (if self.flat { path } else { path.rsplit('/').next().unwrap_or(path) }, None)
                }
            };
            let _row = tree::item(tree::Item {
                name,
                bounds: pill,
                level: row.depth,
                expanded,
                selected: chosen == Some(i),
            });
            match &row.kind {
                RowKind::Folder { key, label, count, expanded } => {
                    let name = key.rsplit('/').next().unwrap_or(key);
                    let entry =
                        EntryIcon::Folder { name, expanded: *expanded, color: p.folder_icon };
                    let icon = tree::entry_icon(
                        (rows_layer, icons),
                        (&layout, (x, top)),
                        (entry, (p.text_muted, &|c| c)),
                    );
                    let lx = layout.label_x(icon);
                    let files = tr!("changed_files.count", count = *count);
                    let count_w = text.shape_line(&files, &small).width;
                    let room = (right - lx - count_w - px(10.0)).max(0.0);
                    let label = ds::ellipsize_start(text, (label, &font), room);
                    let shaped = text.shape_line(&label, &font);
                    draw_text(rows_layer, (&shaped, (lx, baseline), p.text.with_alpha(0.86)));
                    let shaped_count = text.shape_line(&files, &small);
                    draw_text(
                        rows_layer,
                        (
                            &shaped_count,
                            (
                                lx + shaped.width + px(10.0),
                                ds::optical_baseline(top, layout.row_height, &small),
                            ),
                            p.text_muted,
                        ),
                    );
                }
                RowKind::File { index, lit } => {
                    let file = &self.files[*index];
                    let name = if self.flat {
                        file.path.as_str()
                    } else {
                        file.path.rsplit('/').next().unwrap_or(&file.path)
                    };
                    let base_name = file.path.rsplit('/').next().unwrap_or(&file.path);
                    let (icon_id, icon_color) = self.icons.icon(base_name, (icons, p), queries);
                    let deleted = file.state == ChangeState::Deleted;
                    let dim = |c: Rgba| if deleted { c.with_alpha(c.a * 0.5) } else { c };
                    let entry = EntryIcon::File { icon: icon_id, color: icon_color };
                    // A file has no chevron: its icon where a folder's would be.
                    let icon = tree::entry_icon(
                        (rows_layer, icons),
                        (&layout, (x, top)),
                        (entry, (p.text_muted, &dim)),
                    );
                    let lx = layout.label_x(icon);
                    // Its state's badge on the right.
                    let lw = px(ds::CHANGE_BADGE);
                    let badge = Rect::new(
                        ((right - lw).round(), (top + (layout.row_height - lw) / 2.0).round()),
                        (lw, lw),
                    );
                    ds::change_badge((rows_layer, icons, ds), badge, file.state);
                    let old = file
                        .old_path
                        .as_deref()
                        .map(|o| tr!("changed_files.renamed_from", name = o));
                    let old_w =
                        old.as_ref().map_or(0.0, |o| text.shape_line(o, &small).width + px(10.0));
                    let room = (right - lw - px(10.0) - lx - old_w).max(px(40.0));
                    // Its name kept (its extension too); a path's folders cut first.
                    let label = if self.flat {
                        ds::ellipsize_path(text, (name, &font), room)
                    } else {
                        ds::ellipsize_file(text, (name, &font), room)
                    };
                    let lit = if label == name { lit.as_slice() } else { &[] };
                    let name_color = name_color(file.state, p);
                    let width = draw_lit(
                        (rows_layer, text),
                        (&font, &label, (lx, baseline)),
                        ((name_color, p.accent), lit),
                    );
                    if deleted {
                        // Struck through.
                        let y = (top + layout.row_height / 2.0).round();
                        rows_layer.quad(Quad::filled(
                            Rect::new((lx, y), (width, layout.line)),
                            name_color,
                        ));
                    }
                    // After the name: where it was, then its note (cut where the letter is).
                    let mut after = lx + width + px(10.0);
                    let small_base = ds::optical_baseline(top, layout.row_height, &small);
                    if let Some(old) = old {
                        let shaped = text.shape_line(&old, &small);
                        draw_text(rows_layer, (&shaped, (after, small_base), p.text_muted));
                        after += shaped.width + px(10.0);
                    }
                    if let Some(note) = &file.note {
                        let room = right - lw - px(10.0) - after;
                        if room > px(24.0) {
                            let note = ds::ellipsize(text, (note, &small), room);
                            let shaped = text.shape_line(&note, &small);
                            let color = if file.state == ChangeState::Failed {
                                p.warning
                            } else {
                                p.text_muted
                            };
                            draw_text(rows_layer, (&shaped, (after, small_base), color));
                        }
                    }
                }
            }
        }
        let content = self.rows.len() as f32 * layout.row_height;
        // Hidden at rest: shown while scrolled or hovered.
        self.bar.set_auto_hiding(true);
        self.bar.paint(scene, (p, ds.scale), (list, content, self.scroll));
    }

    /// "64 files changed", then on the right: Expand All, Collapse All, Tree / List. Where
    /// the count ends and the buttons begin.
    pub(super) fn paint_header(&mut self, pen: &mut Pen<'_, '_>, header: Rect) -> (f32, f32) {
        let Pen { layer, text, icons, ds } = pen.lend();
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let small = ds.ui_font(-1.0).with_weight(Font::SEMIBOLD);
        let count = tr!("changed_files.changed", count = self.files.len());
        let shaped = text.shape_line(&count, &small);
        draw_text(
            layer,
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
            ds::button(&mut Pen { layer, text, icons, ds }, r, spec);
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
