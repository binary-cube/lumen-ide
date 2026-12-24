//! Painting what opens over the grid.

use super::*;
use crate::ds::Pen;
use crate::ds::ScenePen;
use crate::ds::type_scale;

/// A popup's row under the mouse: lit as a menu's (the theme's hover, small corners).
fn menu_row_hover((layer, ds): (&mut Layer, &Ctx<'_>), row: Rect, hovered: bool) {
    ds::RowHighlight::new(false, hovered)
        .radius(radius::SM)
        .hover(ds::HoverFill::Background)
        .paint(layer, ds, row);
}

impl<S: GridSource> DataGrid<S> {
    /// A long value edited on several lines, over the grid: its column and row, the text,
    /// Apply and Cancel (nothing behind it gets a click until one of them).
    pub(super) fn paint_big(&mut self, pen: &mut ScenePen<'_, '_>, area: Rect) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Some(big) = &self.big else { return };
        let column = self
            .source
            .columns()
            .get(big.col)
            .map(|c| (c.name.clone(), c.type_name.clone()))
            .unwrap_or_default();
        let place = big.place;
        let layer = pen.scene.push_layer(Some(area));
        layer.quad(Quad::filled(area, Rgba::BLACK.with_alpha(0.18)));
        let w = (area.size.width - px(48.0)).min(px(760.0)).max(px(200.0));
        let h = (area.size.height - px(40.0)).min(px(440.0)).max(px(160.0));
        let r = Rect::new(
            (
                (area.min_x() + (area.size.width - w) / 2.0).round(),
                (area.min_y() + (area.size.height - h) / 2.0).round(),
            ),
            (w, h),
        );
        ds::surface((layer, ds), r, (ds::Elevation::High, radius::LG));
        let title_font = ds.ui_font(type_scale::BODY).with_weight(Font::SEMIBOLD);
        let shaped = pen.text.shape_line(&column.0, &title_font);
        draw_text(layer, (&shaped, (r.min_x() + px(18.0), r.min_y() + px(30.0)), p.text));
        let small = ds.ui_font(type_scale::LABEL);
        let row = if place < self.page_rows() {
            i18n::tr!("grid.record", row = grouped(self.row_at(place) + 1))
        } else {
            i18n::t("grid.record_new")
        };
        let sub = format!("{} · {row}", column.1);
        let sub_shaped = pen.text.shape_line(&sub, &small);
        draw_text(
            layer,
            (
                &sub_shaped,
                (r.min_x() + px(18.0) + shaped.width + px(10.0), r.min_y() + px(30.0)),
                p.text_muted,
            ),
        );
        // The text.
        let field = Rect::new(
            (r.min_x() + px(14.0), r.min_y() + px(46.0)),
            (r.size.width - px(28.0), r.size.height - px(46.0 + 58.0)),
        );
        self.hits.push((field, Hit::BigArea));
        // The shared multi-line field: selected with a drag, scrolled with the wheel and its
        // scrollbar, its lines wrapped.
        if let Some(big) = &mut self.big {
            let spec = crate::multiline::MultilineSpec::new("").focused(true);
            big.area.paint(pen, field, spec);
        }
        self.paint_big_footer(pen, (area, r));
    }

    /// The long value's buttons (Apply, Cancel) and, left of them, its keys or its error.
    fn paint_big_footer(&mut self, pen: &mut ScenePen<'_, '_>, (area, r): (Rect, Rect)) {
        let (icons, ds) = (pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let small = ds.ui_font(type_scale::LABEL);
        let layer = pen.scene.push_layer(Some(area));
        let bh = px(30.0);
        let y = r.max_y() - px(14.0) - bh;
        let apply = i18n::t("grid.apply");
        let cancel = i18n::t("grid.cancel");
        let label_font = ds::button_font(ds);
        let aw = pen.text.shape_line(&apply, &label_font).width + px(28.0);
        let a = Rect::new((r.max_x() - px(14.0) - aw, y), (aw, bh));
        ds::primary_button(
            &mut Pen { layer, text: pen.text, icons, ds },
            (a, &apply),
            (true, self.hover == Some(Hit::BigApply)),
        );
        self.hits.push((a, Hit::BigApply));
        let cw = pen.text.shape_line(&cancel, &label_font).width + px(28.0);
        let c = Rect::new((a.min_x() - px(8.0) - cw, y), (cw, bh));
        let hovered = self.hover == Some(Hit::BigCancel);
        ds::secondary_button(
            &mut Pen { layer, text: pen.text, icons, ds },
            (c, &cancel),
            (true, hovered),
        );
        self.hits.push((c, Hit::BigCancel));
        let hint = match self.big.as_ref().and_then(|b| b.error.clone()) {
            Some(error) => (error, p.danger),
            None => (i18n::t("grid.big_hint"), p.text_muted),
        };
        let hint_text =
            ds::ellipsize(pen.text, (&hint.0, &small), (c.min_x() - r.min_x() - px(30.0)).max(0.0));
        let hs = pen.text.shape_line(&hint_text, &small);
        draw_text(
            layer,
            (&hs, (r.min_x() + px(18.0), ds::optical_baseline(y, bh, &small)), hint.1),
        );
    }

    /// The extractors' popover's width: its widest row's, within its least and most.
    fn extract_width(&self, text: &mut TextSystem, (font, ds): (&Font, &Ctx<'_>)) -> f32 {
        let px = |v: f32| ds.px(v);
        let mut width = px(240.0);
        for row in &self.extract_rows {
            let w = match row {
                PopRow::Choice { name, problem, .. } => {
                    text.shape_line(name, font).width
                        + if problem.is_some() { px(24.0) } else { 0.0 }
                }
                PopRow::Toggle { label, .. } | PopRow::Action { label, .. } => {
                    text.shape_line(label, font).width
                }
                PopRow::Heading(_) | PopRow::Note(_) => 0.0,
            };
            width = width.max(w + px(56.0));
        }
        width.min(px(380.0))
    }

    /// A row of the extractors' popover in `line`: a group's heading (a line before all but
    /// the first), an extractor (the chosen one checked, one that can't be used muted with a
    /// warning), an option's checkbox, an action, a note.
    fn paint_extract_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        ((at, row), (line, r)): ((usize, &PopRow), (Rect, Rect)),
        (chosen, options): (&str, extractors::Options),
    ) {
        let (layer, icons, ds) = (&mut *pen.layer, pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let h = line.size.height;
        let font = ds.ui_font(type_scale::FIELD);
        let base = ds::optical_baseline(line.min_y(), h, &font);
        let hit = Hit::ExtractorRow(at);
        let hovered = self.hover == Some(hit);
        let mark = |layer: &mut Layer, icon: &str, color: Rgba| {
            pop_icon((layer, icons, ds), (line, h), (icon, color, false));
        };
        match row {
            PopRow::Heading(label) => {
                paint_pop_heading((layer, pen.text, ds), label, (line, r, at > 0))
            }
            PopRow::Choice { id, name, problem } => {
                let usable = problem.is_none();
                menu_row_hover((layer, ds), line, usable && hovered);
                let on = id.as_str() == chosen;
                if on {
                    mark(layer, "check", p.accent);
                }
                let color = if !usable {
                    p.text_muted.with_alpha(0.7)
                } else if on {
                    p.accent
                } else {
                    p.text
                };
                let shaped = pen.text.shape_line(name, &font);
                draw_text(layer, (&shaped, (line.min_x() + px(30.0), base), color));
                if !usable {
                    pop_icon((layer, icons, ds), (line, h), ("alert", p.warning, true));
                }
                self.hits.push((line, hit));
            }
            PopRow::Toggle { computed, label } => {
                menu_row_hover((layer, ds), line, hovered);
                let on = if *computed { options.skip_computed } else { options.skip_generated };
                let check = if on { ds::Check::On } else { ds::Check::Off };
                ds::checkbox(
                    &mut Pen { layer, text: &mut *pen.text, icons, ds },
                    (line.min_x() + px(7.0), line.min_y() + h / 2.0),
                    (check, true),
                );
                let shaped = pen.text.shape_line(label, &font);
                draw_text(layer, (&shaped, (line.min_x() + px(30.0), base), p.text));
                self.hits.push((line, hit));
            }
            PopRow::Action { command, label } => {
                menu_row_hover((layer, ds), line, hovered);
                let icon = if *command == extractors::OPEN_DIRECTORY_COMMAND {
                    "folder-open"
                } else {
                    "settings"
                };
                mark(layer, icon, p.text_muted);
                let shaped = pen.text.shape_line(label, &font);
                draw_text(layer, (&shaped, (line.min_x() + px(30.0), base), p.text));
                self.hits.push((line, hit));
            }
            PopRow::Note(note) => paint_pop_note((layer, pen.text, ds), note, line),
        }
    }

    /// Under the extractor's pill (or the "…" holding it), right-aligned with it: the groups'
    /// headings, the extractors (the chosen one checked, one that can't be used muted with
    /// its warning), the skips' switches, the module's commands, the note; scrolled when it's
    /// taller than the room under it.
    pub(super) fn paint_extractors(&mut self, pen: &mut ScenePen<'_, '_>) {
        let (icons, ds) = (pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let anchor = |hit: Hit| self.hits.iter().find(|(_, h)| *h == hit).map(|(r, _)| *r);
        let Some(anchor) = anchor(Hit::Extractor).or_else(|| anchor(Hit::More)) else {
            self.extract_area = None;
            return;
        };
        let font = ds.ui_font(type_scale::FIELD);
        let options = extractors::catalog().options();
        let chosen = self.extractor().id().to_owned();
        let height_of = |row: &PopRow| match row {
            PopRow::Heading(_) => px(26.0),
            PopRow::Note(_) => px(30.0),
            _ => px(28.0),
        };
        let width = self.extract_width(pen.text, (&font, ds));
        let content: f32 = self.extract_rows.iter().map(height_of).sum::<f32>() + px(12.0);
        let top = anchor.max_y() + px(6.0);
        let room = (self.geometry.bounds.max_y() - top - px(6.0)).max(px(160.0));
        let height = content.min(room);
        let max_scroll = (content - height).max(0.0);
        self.extract_scroll = self.extract_scroll.clamp(0.0, max_scroll);
        let x = (anchor.max_x() - width).max(self.geometry.bounds.min_x() + px(6.0));
        let r = Rect::new((x, top), (width, height));
        self.extract_area = Some(r);
        let layer = pen.scene.push_layer(None);
        ds::surface((layer, ds), r, (ds::Elevation::Medium, radius::LG));
        let layer = pen.scene.push_layer(Some(r));
        let mut y = r.min_y() + px(6.0) - self.extract_scroll;
        let rows = self.extract_rows.clone();
        for (at, row) in rows.iter().enumerate() {
            let h = height_of(row);
            let line = Rect::new((r.min_x() + px(6.0), y), (r.size.width - px(12.0), h));
            y += h;
            if line.max_y() < r.min_y() || line.min_y() > r.max_y() {
                continue;
            }
            let mut row_pen = Pen { layer: &mut *layer, text: &mut *pen.text, icons, ds };
            self.paint_extract_row(&mut row_pen, ((at, row), (line, r)), (&chosen, options));
        }
        // Taller than the room below the pill: faded edges say there's more to scroll to.
        if max_scroll > 0.0 {
            let hints = pen.scene.push_layer(Some(r));
            ds::scroll_hints(
                (hints, icons, ds),
                ds::ScrollHintsSpec {
                    area: r,
                    axis: ds::Axis::Vertical,
                    before: self.extract_scroll > 0.5,
                    after: self.extract_scroll < max_scroll - 0.5,
                    background: p.popup_background,
                    chip: true,
                },
            );
        }
    }
}

/// A group's heading in a popover: uppercase, muted, a line before it (`after_first`: not the
/// first group).
fn paint_pop_heading(
    (layer, text, ds): (&mut Layer, &mut TextSystem, &Ctx<'_>),
    label: &str,
    (line, r, after_first): (Rect, Rect, bool),
) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let h = line.size.height;
    let heading_font = ds.ui_font(type_scale::SMALL).with_weight(Font::SEMIBOLD);
    if after_first {
        ds::Divider::across((r.min_x() + px(10.0), r.max_x() - px(10.0)), line.min_y().round())
            .paint((&mut *layer, ds));
    }
    let shaped = text.shape_line(&label.to_uppercase(), &heading_font);
    draw_text(
        layer,
        (
            &shaped,
            (
                line.min_x() + px(10.0),
                ds::optical_baseline(line.min_y() + px(4.0), h - px(4.0), &heading_font),
            ),
            p.text_muted,
        ),
    );
}

/// A note in a popover: small, muted, cut to its line.
fn paint_pop_note(
    (layer, text, ds): (&mut Layer, &mut TextSystem, &Ctx<'_>),
    note: &str,
    line: Rect,
) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let h = line.size.height;
    let small = ds.ui_font(type_scale::SMALL);
    let room = line.size.width - px(20.0);
    let cut = ds::ellipsize(text, (note, &small), room);
    let shaped = text.shape_line(&cut, &small);
    draw_text(
        layer,
        (
            &shaped,
            (line.min_x() + px(10.0), ds::optical_baseline(line.min_y(), h, &small)),
            p.text_muted,
        ),
    );
}

/// A popover row's icon: at its start (a check, an action's), or at its end (`at_end`: a
/// warning).
fn pop_icon(
    (layer, icons, ds): (&mut Layer, &icons::Icons, &Ctx<'_>),
    (line, h): (Rect, f32),
    (icon, color, at_end): (&str, Rgba, bool),
) {
    let Some(id) = icons.id(icon) else { return };
    let px = |v: f32| ds.px(v);
    let s = px(13.0);
    let x = if at_end { line.max_x() - px(10.0) - s } else { line.min_x() + px(8.0) };
    let at = Rect::new((x, (line.min_y() + (h - s) / 2.0).round()), (s, s));
    ui_kit::draw_icon((layer, icons), (id, at, color));
}
