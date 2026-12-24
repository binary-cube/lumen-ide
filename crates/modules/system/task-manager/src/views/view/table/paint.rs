//! `TaskManager` drawn: its parts painted on the scene.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The paused band over the table (logical pixels): its height, "Resume" at most this wide and
/// its inset, the band's text inset; its ground (of the warning color).
const PAUSED_BAND_H: f32 = 30.0;
const RESUME_MAX_W: f32 = 110.0;
const RESUME_INSET: f32 = 3.0;
const BAND_TEXT_PAD: f32 = 10.0;
const PAUSED_FILL: f32 = 0.10;
/// The table's ground (of the text's color).
const TABLE_FILL: f32 = 0.025;
/// The keyboard's ring, inset in its row; a group's chevron (logical pixels).
const CURSOR_INSET: f32 = 1.5;
const CHEVRON: f32 = 12.0;
/// A group's header (logical pixels): the room its name keeps from the row's end (not in a
/// table), its text after the chevron.
const NAME_END_ROOM: f32 = 90.0;
const HEADER_TEXT_X: f32 = 18.0;
/// Nothing listed (logical pixels): its middle at most this far down, its text's band above
/// it and its height, its button below it and its height.
const EMPTY_MID_MAX: f32 = 120.0;
const EMPTY_UP: f32 = 30.0;
const EMPTY_H: f32 = 40.0;
const EMPTY_BUTTON_DOWN: f32 = 14.0;
const EMPTY_BUTTON_H: f32 = 30.0;
/// A cell's bar of its share (above the row's bottom, its height), a trend's inset in its row
/// (logical pixels).
const TRACK_UP: f32 = 6.0;
const TRACK_H: f32 = 2.0;
const TREND_INSET: f32 = 7.0;
/// A row's texts (logical pixels): between a name and what follows it, the second line's top
/// and the room it leaves, the first line in two lines' mode.
const NAME_GAP: f32 = 10.0;
const SECOND_LINE_TOP: f32 = 22.0;
const SECOND_LINE_ROOM: f32 = 26.0;
const FIRST_LINE_H: f32 = 26.0;
/// A part's icon and its place; a process's tree guide and its text; an operation's place and
/// its icon, between its state and its detail, the detail and the progress shown only with
/// this much room (logical pixels).
const PART_ICON: f32 = 14.0;
const PART_ICON_X: f32 = 18.0;
const GUIDE_X: f32 = 14.0;
const PROCESS_X: f32 = 44.0;
const OPERATION_X: f32 = 26.0;
const OPERATION_ICON: f32 = 13.0;
const STATE_GAP: f32 = 14.0;
const DETAIL_LEAST: f32 = 60.0;
const PROGRESS_LEAST: f32 = 40.0;
/// An operation that's settled: its icon, quieter (of its color).
const SETTLED_ICON: f32 = 0.7;

impl TaskManager {
    pub(in crate::views::view) fn paint_table(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        page: &PageLayout,
        model: &ViewModel,
    ) {
        let (icons, ds) = (pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let mut rows = page.rows;
        // Paused: a thin band over the rows, with "Resume".
        if self.paused() {
            let band_h = px(PAUSED_BAND_H);
            let band = Rect::new((rows.min_x(), rows.min_y()), (rows.size.width, band_h));
            let layer = pen.scene.push_layer(Some(band));
            layer.quad(
                Quad::filled(band, p.warning.with_alpha(PAUSED_FILL)).rounded(px(radius::SM)),
            );
            let font = ds.ui_font(type_scale::SECONDARY);
            let resume_w =
                ds::primary_width(pen.text, ds, &[&self.texts.labels.resume]).min(px(RESUME_MAX_W));
            let button = Rect::new(
                (band.max_x() - resume_w - px(space::XS), band.min_y() + px(RESUME_INSET)),
                (resume_w, band_h - px(RESUME_INSET * 2.0)),
            );
            let base = ds::optical_baseline(band.min_y(), band_h, &font);
            let room = (button.min_x() - band.min_x() - px(BAND_TEXT_PAD * 2.0)).max(0.0);
            ds::draw_ellipsized(
                (layer, pen.text),
                (&self.texts.labels.paused, &font, p.text),
                ((band.min_x() + px(BAND_TEXT_PAD), base), room),
            );
            let hovered = self.hover == Some(Hit::Resume);
            ds::secondary_button(
                &mut Pen { layer, text: pen.text, icons, ds },
                (button, &self.texts.labels.resume),
                (true, hovered),
            );
            self.hits.push((button, Hit::Resume));
            rows = Rect::new(
                (rows.min_x(), band.max_y() + px(space::XS)),
                (rows.size.width, (rows.size.height - band_h - px(space::XS)).max(0.0)),
            );
        }
        // The table's surface: rounded as the cards around it, without an edge.
        if let Some(table) = page.table {
            let layer = pen.scene.push_layer(Some(table));
            layer.quad(Quad::filled(table, p.text.with_alpha(TABLE_FILL)).rounded(px(radius::MD)));
        }
        if let Some(header) = page.header {
            self.paint_header(pen, page, header);
        }
        let row_h = page.row_height;
        let items = &model.items;
        let content = items.len() as f32 * row_h;
        self.max_scroll = (content - rows.size.height).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);
        let scroll = self.scroll.round();
        // When it scrolls, the scrollbar has a lane of its own: the rows (their bands, the
        // cursor's ring) end before it, never under it.
        let lane = if self.max_scroll > 0.0 {
            ui_components::scrollbar::Scrollbar::track_thickness(ds.scale)
        } else {
            0.0
        };
        let row_w = (rows.size.width - lane).max(0.0);
        let list = tree::TreeList::new(row_h, items.len());
        let visible = list.visible(scroll, rows.size.height);
        // The trend's plots: one a row in view (their room reused).
        if page.columns.shows(ColumnId::Trend) && self.plots.trend.len() < visible.len() {
            self.plots.trend.resize_with(visible.len(), Default::default);
        }
        // The table has the keys after its header's "⋯"; its keys' row gets the ring.
        self.stops.push((rows, Focus::Table));
        let cursor = self.cursor_index(model);
        self.ringed_row =
            cursor.filter(|_| self.shows_ring() && matches!(self.focus, Focus::Table));
        let history = self.history.clone();
        let history = history.as_deref();
        let layer = pen.scene.push_layer(Some(rows));
        // The cells' bars are a share of the busiest part's CPU.
        let highest = model.frame.lines.iter().map(|l| l.cpu).fold(1.0_f32, f32::max);
        for (slot, i) in visible.enumerate() {
            let top = rows.min_y() - scroll + i as f32 * row_h;
            let area = RowArea {
                rect: Rect::new((rows.min_x(), top), (row_w, row_h)),
                clip: rows,
                item: i,
            };
            if cursor == Some(i) {
                self.cursor_rect = inset(area.rect, px(CURSOR_INSET)).intersect(&rows);
            }
            // Every second row tinted and the lines between its columns, as every table's
            // (a group's header and an operation span the row: neither).
            if matches!(items[i], Item::Part { .. } | Item::Process { .. }) {
                ui_components::table::stripe((layer, ds), area.rect, i);
                if page.header.is_some() {
                    let edges = page.columns.edges().map(|(_, x)| x);
                    ui_components::table::column_lines((layer, ds), edges, ((top, row_h), rows));
                }
            }
            match &items[i] {
                Item::Group { key, title, cpu_text, memory_text, running, open, .. } => {
                    let hit = Hit::Group(*key);
                    let lit = self.hover == Some(hit);
                    let r = inset(area.rect, px(CURSOR_INSET));
                    tree::highlight(
                        layer,
                        r,
                        (p.text.with_alpha(if lit { 0.07 } else { 0.035 }), px(radius::SM)),
                    );
                    // The keys on it: their edge, as every row's (one line, no ring around).
                    if self.takes_keys(i) {
                        ds::RowHighlight::new(false, false).radius(radius::SM).keyed(true).paint(
                            layer,
                            ds,
                            inset(area.rect, px(ROW_INSET)),
                        );
                    }
                    let s = px(CHEVRON);
                    let x = area.rect.min_x() + px(space::SM);
                    let at = Rect::new((x, top + (row_h - s) / 2.0), (s, s));
                    tree::chevron((layer, icons), at, (*open, p.text_muted));
                    let font = ds.ui_font(type_scale::SECONDARY).with_weight(Font::SEMIBOLD);
                    let base = ds::optical_baseline(top, row_h, &font);
                    let name_end = match page.list_mode {
                        ListMode::Table => page
                            .columns
                            .get(ColumnId::Name)
                            .map_or(area.rect.max_x(), |(x, w)| x + w),
                        _ => area.rect.max_x() - px(NAME_END_ROOM),
                    };
                    let tx = x + px(HEADER_TEXT_X);
                    ds::draw_ellipsized(
                        (layer, pen.text),
                        (title, &font, p.text),
                        ((tx, base), (name_end - tx).max(0.0)),
                    );
                    let mono = ds.code_font(-1.0);
                    let mbase = ds::optical_baseline(top, row_h, &mono);
                    let cpu_color = match running {
                        Some(n) if *n > 0 => p.accent,
                        _ => p.text_muted,
                    };
                    let cpu_font = if running.is_some() {
                        ds.ui_font(type_scale::LABEL)
                    } else {
                        mono.clone()
                    };
                    match page.list_mode {
                        ListMode::Table => {
                            let cpu_at = if running.is_some() {
                                Some((area.rect.min_x(), area.rect.size.width - px(EDGE)))
                            } else {
                                page.columns.get(ColumnId::Cpu)
                            };
                            if let Some((cx, cw)) = cpu_at {
                                right_text(
                                    (layer, pen.text),
                                    (cpu_text, &cpu_font, cpu_color),
                                    (cx + cw, mbase),
                                );
                            }
                            if let (Some((mx, mw)), Some(memory)) =
                                (page.columns.get(ColumnId::Memory), memory_text)
                            {
                                right_text(
                                    (layer, pen.text),
                                    (memory, &mono, p.text_muted),
                                    (mx + mw, mbase),
                                );
                            }
                        }
                        _ => right_text(
                            (layer, pen.text),
                            (
                                cpu_text,
                                &if running.is_some() {
                                    cpu_font
                                } else {
                                    ds.ui_font(type_scale::SECONDARY)
                                },
                                cpu_color,
                            ),
                            (area.rect.max_x() - px(EDGE), mbase),
                        ),
                    }
                    self.push_row_hit(&area, hit);
                }
                Item::Part { index, texts, others } => {
                    let line = &model.frame.lines[*index];
                    let trend = history
                        .and_then(|h| h.part(&line.key))
                        .map(|t| Samples::from_slices(t.get(Metric::Cpu).as_slices()));
                    let generation = history.map_or(0, crate::collector::History::generation);
                    let slots = history.map_or(60, crate::collector::History::capacity);
                    let part =
                        PartRow { line, texts, others, highest, trend, generation, slots, slot };
                    self.paint_part(
                        &mut Pen { layer, text: pen.text, icons, ds },
                        (page, &area),
                        (&part, model),
                    );
                }
                Item::Process { part, process, texts } => {
                    let line = &model.frame.lines[*part];
                    let selected = self.selected.as_deref() == Some(line.key.as_str());
                    self.paint_process(
                        &mut Pen { layer, text: pen.text, icons, ds },
                        (page, &area),
                        (texts, selected, (line.processes[*process].cpu, highest)),
                    );
                }
                Item::Operation(operation) => self.paint_operation(
                    &mut Pen { layer, text: pen.text, icons, ds },
                    (page, &area),
                    operation,
                ),
            }
        }
        if items.is_empty() {
            let layer = pen.scene.push_layer(Some(rows));
            if model.frame.lines.is_empty() {
                let loader = ds::Loader::with_text(&self.texts.labels.collecting);
                let w = loader.width(pen.text, ds);
                let x = (rows.min_x() + (rows.size.width - w) / 2.0).round();
                ds::loader(
                    &mut Pen { layer, text: pen.text, icons, ds },
                    (x, rows.min_y() + (rows.size.height / 2.0).min(px(EMPTY_MID_MAX))),
                    &loader,
                );
            } else {
                let mid = rows.min_y() + (rows.size.height / 2.0).min(px(EMPTY_MID_MAX));
                let message =
                    Rect::new((rows.min_x(), mid - px(EMPTY_UP)), (rows.size.width, px(EMPTY_H)));
                ds::empty_state(
                    &mut Pen { layer, text: pen.text, icons, ds },
                    message,
                    (&self.texts.labels.nothing_matches, None),
                );
                let w = ds::primary_width(pen.text, ds, &[&self.texts.labels.clear_filter]);
                let button = Rect::new(
                    (
                        (rows.min_x() + (rows.size.width - w) / 2.0).round(),
                        mid + px(EMPTY_BUTTON_DOWN),
                    ),
                    (w, px(EMPTY_BUTTON_H)),
                );
                let hovered = self.hover == Some(Hit::ClearFilter);
                ds::secondary_button(
                    &mut Pen { layer, text: pen.text, icons, ds },
                    (button, &self.texts.labels.clear_filter),
                    (true, hovered),
                );
                self.hits.push((button, Hit::ClearFilter));
            }
        }
        self.bar.paint(pen.scene, (p, ds.scale), (rows, content, scroll));
    }

    /// The columns' headers (a click sorts by one; its arrow says which way) and the "⋯"
    /// choosing them.
    pub(super) fn paint_header(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        page: &PageLayout,
        header: Rect,
    ) {
        let (icons, ds) = (pen.icons, pen.ds);
        let px = |v: f32| ds.px(v);
        ui_components::table::header_band_rounded(pen.scene, ds, (header, px(radius::MD)));
        let layer = pen.scene.push_layer(Some(header));
        let (sorted, descending) = self.state().sort;
        let sorted = column_of(sorted);
        let half = page.columns.gap / 2.0;
        for &(column, x, w) in &page.columns.shown {
            let hovered = self.hover == Some(Hit::Header(column));
            let rect = Rect::new((x - half, header.min_y()), (w + 2.0 * half, header.size.height));
            let on = column == sorted;
            let cell = ui_components::table::HeaderCell {
                rect,
                name: self.texts.labels.column(column),
                subtitle: self.texts.labels.subtitle(column),
                right: column.numeric(),
                hovered: hovered && super::super::sort_column(column).is_some(),
                sorted: on.then_some(descending),
                strong: on,
                pad: half,
            };
            ui_components::table::header_cell(
                &mut Pen { layer, text: pen.text, icons, ds },
                &cell,
                0.0,
            );
            self.hits.push((rect, Hit::Header(column)));
        }
        // The edges between the columns (dragged to resize, double-clicked to fit): the one
        // held or under the mouse lit.
        let held = self.resizing.map(|(c, ..)| c);
        for (column, x) in page.columns.edges() {
            let grip =
                Rect::new((x - px(GRIP), header.min_y()), (px(GRIP) * 2.0, header.size.height));
            let lit =
                held == Some(column) || (held.is_none() && self.hover == Some(Hit::Edge(column)));
            ui_components::table::header_edge((layer, ds), (x, header), lit);
            self.hits.push((grip, Hit::Edge(column)));
        }
        if let Some(chooser) = page.chooser {
            let hit = Hit::Open(Popover::Columns);
            let open = self.popover.is_some_and(|(p, _)| p == Popover::Columns);
            let spec = quiet_icon("more-horizontal").hovered(self.hover == Some(hit)).on(open);
            ds::button(&mut Pen { layer, text: pen.text, icons, ds }, chooser, spec);
            self.hits.push((chooser, hit));
            self.stops.push((chooser, Focus::Chooser));
        }
        ui_components::table::header_rule(layer, ds, header);
    }

    /// A part's row in the table: its name (cut, remembered for its tooltip), then each
    /// column's cell.
    fn paint_part_table(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (page, area): (&PageLayout, &RowArea),
        (part, model, (name_x, base)): (&PartRow<'_>, &ViewModel, (f32, f32)),
    ) {
        let ds = pen.ds;
        let (top, row_h) = (area.rect.min_y(), area.rect.size.height);
        let font = ds.ui_font(type_scale::FIELD);
        let name_end = page.columns.get(ColumnId::Name).map_or(area.rect.max_x(), |(x, w)| x + w);
        let room = (name_end - name_x).max(0.0);
        let (w, cut) = ds::draw_ellipsized(
            (pen.layer, pen.text),
            (&part.line.name, &font, ds.palette.text),
            ((name_x, base), room),
        );
        if cut {
            self.cut.push((Rect::new((name_x, top), (w, row_h)), area.item));
        }
        for &(column, x, w) in &page.columns.shown {
            self.paint_cell(pen, (column, x, w), (part, model, area));
        }
    }

    /// A part's cell in column `column` (`x`, `w` wide): a figure on the right (CPU with a
    /// fine bar of its share of the busiest), the project, the trend, the detail.
    fn paint_cell(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (column, x, w): (ColumnId, f32, f32),
        (part, model, area): (&PartRow<'_>, &ViewModel, &RowArea),
    ) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let line = part.line;
        let (top, row_h) = (area.rect.min_y(), area.rect.size.height);
        let mono = ds.code_font(-1.0);
        let mbase = ds::optical_baseline(top, row_h, &mono);
        let right = x + w;
        let value = |c: Column| part.texts.get(c);
        let figure = match column {
            ColumnId::Memory => Some(Column::Memory),
            ColumnId::Network => Some(Column::Net),
            ColumnId::Disk => Some(Column::Disk),
            ColumnId::Gpu => Some(Column::Gpu),
            ColumnId::Threads => Some(Column::Threads),
            _ => None,
        };
        if let Some(c) = figure {
            cell(pen, (value(c), &mono, p, false), (right, mbase));
            return;
        }
        match column {
            ColumnId::Cpu => {
                // A fine bar under the number: its share of the busiest.
                if (line.threads > 0 || !line.processes.is_empty()) && line.cpu > 0.0 {
                    let track = Rect::new((x, top + row_h - px(TRACK_UP)), (w, px(TRACK_H)));
                    cpu_bar(line.cpu / part.highest, p)
                        .fill_alpha(PART_CPU_ALPHA)
                        .track_alpha(TRACK_ALPHA)
                        .paint_bar(pen.layer, ds, track);
                }
                cell(pen, (value(Column::Cpu), &mono, p, line.cpu > 80.0), (right, mbase));
            }
            ColumnId::Project => {
                let name = line
                    .project
                    .and_then(|id| model.frame.projects.iter().find(|pr| pr.id == id))
                    .map_or("—", |pr| pr.name.as_str());
                let small = ds.ui_font(type_scale::SECONDARY);
                let b = ds::optical_baseline(top, row_h, &small);
                ds::draw_ellipsized(
                    (pen.layer, pen.text),
                    (name, &small, p.text_muted),
                    ((x, b), w),
                );
            }
            ColumnId::Trend => self.paint_trend(pen, (x, w), (part, model, area)),
            ColumnId::Detail => {
                let small = ds.ui_font(type_scale::LABEL);
                let b = ds::optical_baseline(top, row_h, &small);
                ds::draw_ellipsized(
                    (pen.layer, pen.text),
                    (&line.detail, &small, p.text_muted),
                    ((x, b), w),
                );
            }
            _ => {}
        }
    }

    /// A part's CPU trend in its cell (`x`, `w` wide): its samples reduced to the cell's
    /// width, kept by what they're made from.
    fn paint_trend(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x, w): (f32, f32),
        (part, model, area): (&PartRow<'_>, &ViewModel, &RowArea),
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let (Some(samples), Some(cache)) = (part.trend, self.plots.trend.get_mut(part.slot)) else {
            return;
        };
        let (top, row_h) = (area.rect.min_y(), area.rect.size.height);
        let rect = Rect::new((x, top + px(TREND_INSET)), (w, row_h - px(TREND_INSET * 2.0)));
        let key = part.generation.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ ((area.item as u64) << 40)
            ^ model.stamp.0
            ^ (model.stamp.1 << 20);
        let plot =
            cache.get((key, samples), (part.slots, w as usize), summary::reduce(Metric::Cpu));
        let max = ui_components::charts::spark::scale_for(plot.peak, 5.0);
        sparkline(
            (pen.layer, ds),
            (rect, plot, max),
            (summary::color(ds.palette, Metric::Cpu), Style::Steps),
        );
    }

    /// A part's row as a list (narrow pages): the sorted metric on the right, large, the name
    /// before it; on two lines, the other figures under the name.
    fn paint_part_compact(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (page, area): (&PageLayout, &RowArea),
        (part, (name_x, base), first_line): (&PartRow<'_>, (f32, f32), f32),
    ) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let (top, row_h) = (area.rect.min_y(), area.rect.size.height);
        let font = ds.ui_font(type_scale::FIELD);
        let sorted = self.state().sort.0;
        // The sorted metric on the right, large; the name before it.
        let metric =
            if sorted == Column::Name { part.texts.cpu.as_deref() } else { part.texts.get(sorted) };
        let metric = metric.unwrap_or("—");
        let big = ds.ui_font(type_scale::BODY).with_weight(Font::SEMIBOLD);
        let mw = pen.text.shape_line(metric, &big).width;
        let right = area.rect.max_x() - px(EDGE);
        draw_text(
            pen.layer,
            (
                &pen.text.shape_line(metric, &big),
                (right - mw, ds::optical_baseline(top, first_line, &big)),
                p.text,
            ),
        );
        let room = (right - mw - px(NAME_GAP) - name_x).max(0.0);
        let (w, cut) = ds::draw_ellipsized(
            (pen.layer, pen.text),
            (&part.line.name, &font, p.text),
            ((name_x, base), room),
        );
        if cut {
            self.cut.push((Rect::new((name_x, top), (w, first_line)), area.item));
        }
        if page.list_mode == ListMode::TwoLines && !part.others.is_empty() {
            let small = ds.ui_font(type_scale::LABEL);
            let b = ds::optical_baseline(
                top + px(SECOND_LINE_TOP),
                row_h - px(SECOND_LINE_ROOM),
                &small,
            );
            ds::draw_ellipsized(
                (pen.layer, pen.text),
                (part.others, &small, p.text_muted),
                ((name_x, b), (right - name_x).max(0.0)),
            );
        }
    }

    pub(super) fn paint_part(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (page, area): (&PageLayout, &RowArea),
        (part, model): (&PartRow<'_>, &ViewModel),
    ) {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let line = part.line;
        let top = area.rect.min_y();
        let row_h = area.rect.size.height;
        let selected = self.selected.as_deref() == Some(line.key.as_str());
        self.row_background((pen.layer, ds), area, selected);
        self.push_row_hit(area, Hit::Row(area.item));
        let font = ds.ui_font(type_scale::FIELD);
        let x0 = area.rect.min_x() + px(space::SM);
        // Its chevron (when it started programs), its group's icon, its name.
        let has_programs = !line.processes.is_empty();
        let chevron =
            Rect::new((x0, top + (row_h - px(space::MD)) / 2.0), (px(CHEVRON), px(CHEVRON)));
        if has_programs {
            let open = self.state().expanded.contains(&line.key);
            tree::chevron((pen.layer, pen.icons), chevron, (open, p.text_muted));
        }
        let icon = px(PART_ICON);
        let icon_x = x0 + px(PART_ICON_X);
        let first_line = match page.list_mode {
            ListMode::TwoLines => px(FIRST_LINE_H),
            _ => row_h,
        };
        if let Some(id) = pen.icons.id(group_icon(line.group)) {
            let at = Rect::new((icon_x, top + (first_line - icon) / 2.0), (icon, icon));
            ui_kit::draw_icon((pen.layer, pen.icons), (id, at, p.text_muted));
        }
        let name_x = icon_x + icon + px(space::SM);
        let base = ds::optical_baseline(top, first_line, &font);
        match page.list_mode {
            ListMode::Table => {
                self.paint_part_table(pen, (page, area), (part, model, (name_x, base)))
            }
            ListMode::TwoLines | ListMode::OneLine => {
                self.paint_part_compact(pen, (page, area), (part, (name_x, base), first_line));
            }
        }
        if has_programs {
            // The chevron opens its programs (over the row's hit).
            let hit = inset(
                Rect::new(
                    (chevron.min_x() - px(space::XS), top),
                    (chevron.size.width + px(space::SM), first_line),
                ),
                0.0,
            );
            if let Some(r) = hit.intersect(&area.clip) {
                self.hits.push((r, Hit::Expand(area.item)));
            }
        }
    }

    pub(super) fn paint_process(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (page, area): (&PageLayout, &RowArea),
        (texts, selected, (cpu, highest)): (&ProcessTexts, bool, (f32, f32)),
    ) {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let top = area.rect.min_y();
        let row_h = area.rect.size.height;
        self.row_background((pen.layer, ds), area, false);
        self.push_row_hit(area, Hit::Row(area.item));
        // A guide from its part.
        let gx = area.rect.min_x() + px(GUIDE_X);
        tree::guides(pen.layer, (0..1, |_| gx), ((top, row_h), ds.line(), p.indent_guide));
        let x = area.rect.min_x() + px(PROCESS_X);
        let font = ds.code_font(-1.5);
        let base = ds::optical_baseline(top, row_h, &font);
        let mono = ds.code_font(-1.0);
        let mbase = ds::optical_baseline(top, row_h, &mono);
        let muted = if selected { p.text } else { p.text_muted };
        match page.list_mode {
            ListMode::Table => {
                let name_end =
                    page.columns.get(ColumnId::Name).map_or(area.rect.max_x(), |(x, w)| x + w);
                ds::draw_ellipsized(
                    (pen.layer, pen.text),
                    (&texts.name, &font, muted),
                    ((x, base), (name_end - x).max(0.0)),
                );
                for &(column, cx, w) in &page.columns.shown {
                    let value = match column {
                        ColumnId::Cpu => {
                            if cpu > 0.0 {
                                let track =
                                    Rect::new((cx, top + row_h - px(TRACK_UP)), (w, px(TRACK_H)));
                                cpu_bar(cpu / highest, p)
                                    .fill_alpha(PROCESS_CPU_ALPHA)
                                    .fill_only()
                                    .paint_bar(pen.layer, ds, track);
                            }
                            &texts.cpu
                        }
                        ColumnId::Memory => &texts.memory,
                        ColumnId::Disk => &texts.disk,
                        _ => continue,
                    };
                    right_text((pen.layer, pen.text), (value, &mono, muted), (cx + w, mbase));
                }
            }
            ListMode::TwoLines | ListMode::OneLine => {
                let right = area.rect.max_x() - px(EDGE);
                let w = pen.text.shape_line(&texts.cpu, &mono).width;
                right_text((pen.layer, pen.text), (&texts.cpu, &mono, muted), (right, mbase));
                ds::draw_ellipsized(
                    (pen.layer, pen.text),
                    (&texts.name, &font, muted),
                    ((x, base), (right - w - px(NAME_GAP) - x).max(0.0)),
                );
            }
        }
    }

    /// An operation: its kind's icon, what it's on, where it is (on the right), how far (a
    /// thin bar along the row's foot).
    pub(super) fn paint_operation(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (page, area): (&PageLayout, &RowArea),
        operation: &OperationRow,
    ) {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let a = &operation.activity;
        let top = area.rect.min_y();
        let row_h = area.rect.size.height;
        self.row_background((pen.layer, ds), area, false);
        self.push_row_hit(area, Hit::Row(area.item));
        let outcome = a.ended.as_ref().map(|(_, o)| o);
        let color = match outcome {
            None => p.accent,
            Some(Outcome::Done) => summary::color(p, Metric::Memory),
            Some(Outcome::Failed(_)) => p.danger,
            Some(Outcome::Stopped) => p.warning,
        };
        let x0 = area.rect.min_x() + px(OPERATION_X);
        let s = px(OPERATION_ICON);
        if let Some(id) = pen.icons.id(kind_icon(a.kind)) {
            let at = Rect::new((x0, top + (row_h - s) / 2.0), (s, s));
            ui_kit::draw_icon(
                (pen.layer, pen.icons),
                (id, at, if a.running() { color } else { color.with_alpha(SETTLED_ICON) }),
            );
        }
        let right = area.rect.max_x() - px(EDGE);
        let state_font = ds.ui_font(type_scale::LABEL);
        let state_w = pen.text.shape_line(&operation.status, &state_font).width;
        right_text(
            (pen.layer, pen.text),
            (&operation.status, &state_font, if a.running() { p.text } else { color }),
            (right, ds::optical_baseline(top, row_h, &state_font)),
        );
        let font = ds.ui_font(type_scale::FIELD);
        let name_x = x0 + s + px(space::SM);
        let subject_end = match (page.list_mode, page.columns.get(ColumnId::Name)) {
            (ListMode::Table, Some((x, w))) => (x + w).min(right - state_w - px(space::MD)),
            _ => right - state_w - px(space::MD),
        };
        let (w, _) = ds::draw_ellipsized(
            (pen.layer, pen.text),
            (&a.subject, &font, if a.running() { p.text } else { p.text_muted }),
            ((name_x, ds::optical_baseline(top, row_h, &font)), (subject_end - name_x).max(0.0)),
        );
        // Its kind and how much, after the subject when there's room.
        let small = ds.ui_font(type_scale::LABEL);
        let detail_x = name_x + w + px(NAME_GAP);
        let room = right - state_w - px(STATE_GAP) - detail_x;
        if room > px(DETAIL_LEAST) {
            let b = ds::optical_baseline(top, row_h, &small);
            let end = right - state_w - px(STATE_GAP);
            paint_kind_and_progress(pen, operation, ((detail_x, b), end));
        }
        let fraction = match (outcome, a.total) {
            (Some(Outcome::Done), _) => 1.0,
            (_, Some(total)) if total > 0 => (a.done as f32 / total as f32).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let track = Rect::new(
            (name_x, top + row_h - px(space::XS)),
            ((right - name_x).max(0.0), px(TRACK_H)),
        );
        ds::ProgressBar::of(fraction)
            .color(color)
            .fill_alpha(if a.running() { RUNNING_ALPHA } else { SETTLED_ALPHA })
            .track_alpha(TRACK_ALPHA)
            .min_fill(0.0)
            .radius(BAR_RADIUS)
            .paint_bar(pen.layer, ds, track);
    }
}

/// An operation's kind after its subject, then how far it got when there's room before `end`.
fn paint_kind_and_progress(
    pen: &mut Pen<'_, '_>,
    operation: &OperationRow,
    ((x, base), end): ((f32, f32), f32),
) {
    let ds = pen.ds;
    let px = |v: f32| ds.px(v);
    let small = ds.ui_font(type_scale::LABEL);
    let (kw, _) = ds::draw_ellipsized(
        (pen.layer, pen.text),
        (&operation.kind, &small, ds.palette.text_muted),
        ((x, base), end - x),
    );
    let progress_x = x + kw + px(space::SM);
    if end - progress_x > px(PROGRESS_LEAST) {
        ds::draw_ellipsized(
            (pen.layer, pen.text),
            (&operation.progress, &small, ds.palette.text_muted),
            ((progress_x, base), end - progress_x),
        );
    }
}
