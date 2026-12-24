//! The range picker drawn: its presets, its fields, the months, its footer.

use super::*;
use crate::ds::Pen;
use crate::ds::ScenePen;
use crate::ds::type_scale;

impl DateRangePicker {
    /// It under `anchor` (the pill opening it), within `view`: two months when they fit,
    /// one when narrow; over `anchor` when there's no room below.
    pub fn paint(&mut self, pen: &mut ScenePen<'_, '_>, anchor: Rect, view: Rect) {
        let (icons, ds) = (pen.icons, pen.ds);
        let px = |v: f32| ds.px(v);
        let room = view.size.width - px(16.0);
        self.two = px(Self::size(true).0) <= room;
        let (w, h) = Self::size(self.two);
        let (w, h) = (px(w).min(room), px(h));
        let place = ds::PopoverPlace {
            side: ds::PopoverSide::Below,
            right: false,
            gap: px(ds::POPOVER_GAP),
            margin: px(8.0),
            bottom: px(ds::POPOVER_GAP),
        };
        let (at, _) = ds::popover_rect(anchor, (w, h), (view, place));
        let rect = Rect::new((at.min_x().round(), at.min_y().round()), (w.round(), h.round()));
        self.rect = rect;
        self.hits.clear();
        self.hits.push((rect, Part::Inside));
        let p = ds.palette;
        let layer = pen.scene.push_layer(Some(view));
        ds::surface_with(
            (layer, ds),
            rect,
            ((ds::Elevation::High, radius::LG), p.hover_background),
        );
        let layer = pen.scene.push_layer(Some(rect));
        self.paint_presets(&mut Pen { layer, text: pen.text, icons, ds }, rect);
        let left = rect.min_x() + px(PRESETS_W) + px(PAD) * 2.0;
        ds::Divider::down(
            (left - px(PAD)).round(),
            (rect.min_y() + px(PAD), rect.max_y() - px(FOOTER_H)),
        )
        .paint((layer, ds));
        let mut y = rect.min_y() + px(PAD);
        self.paint_fields(
            &mut Pen { layer, text: pen.text, icons, ds },
            (left, y, rect.max_x() - px(PAD)),
        );
        y += px(FIELDS_H) + px(12.0);
        let months = if self.two { 2 } else { 1 };
        for i in 0..months {
            let x = left + i as f32 * (px(CELL) * 7.0 + px(MONTH_GAP));
            self.paint_month(
                &mut crate::ds::Pen { layer, text: pen.text, icons, ds },
                (self.month.add_months(i), (x, y)),
                (i == 0, i == months - 1),
            );
        }
        self.paint_footer(&mut Pen { layer, text: pen.text, icons, ds }, rect);
    }

    pub(super) fn paint_presets(&mut self, pen: &mut Pen<'_, '_>, rect: Rect) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let row_h = px(30.0);
        let x = rect.min_x() + px(PAD) - px(6.0);
        for (i, preset) in self.presets.iter().enumerate() {
            let r = Rect::new(
                (x, rect.min_y() + px(PAD) + i as f32 * row_h),
                (px(PRESETS_W) + px(6.0), row_h),
            );
            let row = ds::CheckRowSpec::new(
                &preset.label,
                self.preset == Some(i),
                self.hover == Some(Part::Preset(i)),
            );
            ds::check_row(pen, r, row);
            self.hits.push((r, Part::Preset(i)));
        }
    }

    pub(super) fn paint_fields(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (left, y, right): (f32, f32, f32),
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let arrow = pen.text.shape_line("→", &ds.ui_font(type_scale::BODY));
        let field_w = ((right - left - arrow.width - px(24.0)) / 2.0).max(px(80.0)).min(px(200.0));
        let h = px(FIELDS_H);
        let format = kernel::hash::fnv64(&self.locale.format);
        if self.texts.hint.as_ref().is_none_or(|(seen, _)| *seen != format) {
            self.texts.hint = Some((format, self.locale.format.to_uppercase()));
        }
        let hint = self.texts.hint.take().unwrap_or_default();
        let placeholder = &hint.1;
        for (i, field) in [PickerField::From, PickerField::To].into_iter().enumerate() {
            let x = left + i as f32 * (field_w + arrow.width + px(24.0));
            let r = Rect::new((x, y), (field_w, h));
            let bad = self.bad(field);
            let mut style = ds::search_input_style(ds, h);
            style.lead = 0.0;
            style.padding = px(10.0);
            style.radius = px(radius::MD);
            style.font = ds.code_font(-0.5);
            if bad {
                style.border = p.danger;
                style.border_focused = p.danger;
            }
            let input = if field == PickerField::From { &self.from } else { &self.to };
            input.paint(
                (pen.layer, pen.text),
                (r, self.field == Some(field)),
                (placeholder, &style),
            );
            self.hits.push((r, if field == PickerField::From { Part::From } else { Part::To }));
            if i == 0 {
                draw_text(
                    pen.layer,
                    (
                        &arrow,
                        (
                            r.max_x() + px(12.0),
                            ds::optical_baseline(y, h, &ds.ui_font(type_scale::BODY)),
                        ),
                        p.text_muted,
                    ),
                );
            }
        }
        self.texts.hint = Some(hint);
    }

    /// A month's header: ‹ Month Year › (the arrows only on the first and the last month
    /// shown), then the weekdays' initials, from the locale's first one.
    fn paint_month_head(
        &mut self,
        pen: &mut crate::ds::Pen<'_, '_>,
        (month, (x, y)): (Date, (f32, f32)),
        (first, last): (bool, bool),
    ) {
        let (layer, text, icons, ds) = (&mut *pen.layer, &mut *pen.text, pen.icons, &pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let cell = px(CELL);
        let width = cell * 7.0;
        let strong = ds.ui_font(type_scale::FIELD).with_weight(Font::SEMIBOLD);
        let name = self.locale.months.get(month.month as usize - 1).map_or("", String::as_str);
        let title = &mut self.texts.title;
        title.clear();
        {
            use std::fmt::Write;
            let _ = write!(title, "{name} {}", month.year);
        }
        let title = text.shape_line(title, &strong);
        draw_text(
            layer,
            (
                &title,
                (
                    (x + (width - title.width) / 2.0).round(),
                    ds::optical_baseline(y, px(HEADER_H), &strong),
                ),
                p.text,
            ),
        );
        let s = px(ds::button_size::COMPACT);
        for (show, part, icon, ax) in [
            (first, Part::Prev, "chevron-left", x),
            (last, Part::Next, "chevron-right", x + width - s),
        ] {
            if !show {
                continue;
            }
            let r = Rect::new((ax, y + (px(HEADER_H) - s) / 2.0), (s, s));
            let spec = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                .icon(icon)
                .rest_tone(ds::Tone::Neutral)
                .hovered(self.hover == Some(part));
            ds::button(&mut Pen { layer, text, icons, ds }, r, spec);
            self.hits.push((r, part));
        }
        let wy = y + px(HEADER_H);
        let small = ds.ui_font(type_scale::SMALL).with_weight(Font::SEMIBOLD);
        for c in 0..7u32 {
            let wd = ((self.locale.week_start + c) % 7) as usize;
            let label = self.locale.weekdays.get(wd).map_or("", String::as_str);
            let shaped = text.shape_line(label, &small);
            let cx = x + c as f32 * cell + (cell - shaped.width) / 2.0;
            draw_text(
                layer,
                (
                    &shaped,
                    (cx.round(), ds::optical_baseline(wy, px(WEEKDAYS_H), &small)),
                    p.text_muted,
                ),
            );
        }
    }

    pub(super) fn paint_month(
        &mut self,
        pen: &mut crate::ds::Pen<'_, '_>,
        (month, (x, y)): (Date, (f32, f32)),
        (first, last): (bool, bool),
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let cell = px(CELL);
        self.paint_month_head(pen, (month, (x, y)), (first, last));
        let (layer, text, ds) = (&mut *pen.layer, &mut *pen.text, &pen.ds);
        let wy = y + px(HEADER_H);
        // The days.
        let font = ds.ui_font(type_scale::FIELD);
        let gy = wy + px(WEEKDAYS_H);
        let preview_end = match (self.start, self.end, self.hover) {
            (Some(_), None, Some(Part::Day(d))) if self.allowed(d) => Some(d),
            _ => None,
        };
        let span = match (self.start, self.end.or(preview_end)) {
            (Some(a), Some(b)) => Some(if a <= b { (a, b) } else { (b, a) }),
            (Some(a), None) => Some((a, a)),
            _ => None,
        };
        for (i, day) in
            month_grid(month.year, month.month, self.locale.week_start).into_iter().enumerate()
        {
            if day.month != month.month {
                continue;
            }
            let (row, col) = (i / 7, i % 7);
            let r = Rect::new((x + col as f32 * cell, gy + row as f32 * cell), (cell, cell));
            let inner = Rect::new(
                (r.min_x() + px(1.0), r.min_y() + px(1.0)),
                (cell - px(2.0), cell - px(2.0)),
            );
            let allowed = self.allowed(day);
            let in_span = span.is_some_and(|(a, b)| a <= day && day <= b);
            let is_end = span.is_some_and(|(a, b)| day == a || day == b);
            let lit = allowed && self.hover == Some(Part::Day(day));
            let marks = DayMarks {
                in_span,
                is_end,
                lit,
                today: day == self.today,
                keyed: day == self.cursor && self.field.is_none(),
            };
            paint_day_ground((layer, ds), (r, inner), (day, span, marks));
            let color = if is_end {
                Rgba::WHITE
            } else if !allowed {
                p.text_muted.with_alpha(0.45)
            } else {
                p.text
            };
            let shaped = text.shape_line(day_label(day.day), &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (
                        (r.min_x() + (cell - shaped.width) / 2.0).round(),
                        ds::optical_baseline(r.min_y(), cell, &font),
                    ),
                    color,
                ),
            );
            if allowed {
                self.hits.push((r, Part::Day(day)));
            }
        }
    }

    pub(super) fn paint_footer(&mut self, pen: &mut Pen<'_, '_>, rect: Rect) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let top = rect.max_y() - px(FOOTER_H);
        ds::Divider::across((rect.min_x(), rect.max_x()), top).paint((pen.layer, ds));
        let mid = top + px(FOOTER_H) / 2.0;
        let key = (i18n::generation(), self.start, self.end, self.today);
        if self.texts.footer.as_ref().is_none_or(|(seen, _)| *seen != key) {
            let hint = match (self.start, self.end) {
                (None, _) => i18n::t("time.picker_pick_first"),
                (Some(_), None) => i18n::t("time.picker_pick_last"),
                (Some(a), Some(b)) => self.locale.range((a, b), self.today),
            };
            let words = [hint, i18n::t("time.picker_apply"), i18n::t("time.picker_cancel")];
            self.texts.footer = Some((key, words));
        }
        let footer = self.texts.footer.take();
        let [hint, apply, cancel] =
            footer.as_ref().map_or([""; 3], |(_, w)| w.each_ref().map(String::as_str));
        let small = ds.ui_font(type_scale::SECONDARY);
        let shaped = pen.text.shape_line(hint, &small);
        draw_text(
            pen.layer,
            (
                &shaped,
                (rect.min_x() + px(PAD), ds::optical_baseline(top, px(FOOTER_H), &small)),
                p.text_muted,
            ),
        );
        let bw = ds::primary_width(pen.text, ds, &[apply, cancel]);
        let bh = px(ds::BUTTON_H);
        let apply_r = Rect::new((rect.max_x() - px(PAD) - bw, (mid - bh / 2.0).round()), (bw, bh));
        let cancel_r = Rect::new((apply_r.min_x() - px(8.0) - bw, apply_r.min_y()), (bw, bh));
        ds::secondary_button(pen, (cancel_r, cancel), (true, self.hover == Some(Part::Cancel)));
        ds::primary_button(
            pen,
            (apply_r, apply),
            (self.can_apply(), self.hover == Some(Part::Apply)),
        );
        self.hits.push((cancel_r, Part::Cancel));
        self.hits.push((apply_r, Part::Apply));
        self.texts.footer = footer;
    }

    /// Space picks the day the keys are on (`false`: a field has the keys, it's typed).
    pub fn space(&mut self) -> bool {
        if self.field.is_some() {
            return false;
        }
        self.pick(self.cursor);
        true
    }

    /// Its size (logical pixels) for two months or one.
    pub(super) fn size(two: bool) -> (f32, f32) {
        let month = CELL * 7.0;
        let months = if two { month * 2.0 + MONTH_GAP } else { month };
        let w = PRESETS_W + PAD * 3.0 + months;
        let h = PAD * 2.0 + FIELDS_H + 12.0 + HEADER_H + WEEKDAYS_H + CELL * 6.0 + FOOTER_H;
        (w, h)
    }

    /// Where it's drawn (from the last paint): a press outside it closes it.
    pub fn rect(&self) -> Rect {
        self.rect
    }
}

/// What a day of the grid is: in the range chosen (or being chosen), one of its ends, under
/// the mouse, today, the keys' day.
#[derive(Clone, Copy)]
struct DayMarks {
    in_span: bool,
    is_end: bool,
    lit: bool,
    today: bool,
    keyed: bool,
}

/// A day's ground: the range's band between its ends; an end solid in the accent (joined to
/// the days between: square on its inner side, out to the cell's edge; a single day stays
/// round); a faint fill under the mouse; today ringed in the accent; the keys' day ringed —
/// not a range's end: solid already, a ring on it would set one end apart from the other.
fn paint_day_ground(
    (layer, ds): (&mut render_api::Layer, &crate::ds::Ctx<'_>),
    (r, inner): (Rect, Rect),
    (day, span, marks): (Date, Option<(Date, Date)>, DayMarks),
) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let cell = r.size.width;
    let DayMarks { in_span, is_end, lit, today, keyed } = marks;
    if in_span && !is_end {
        layer.quad(Quad::filled(
            Rect::new((r.min_x(), inner.min_y()), (cell, inner.size.height)),
            p.accent.with_alpha(0.16),
        ));
    }
    if is_end {
        layer.quad(Quad::filled(inner, p.accent).rounded(px(radius::MD)));
        // A range's ends join the days between: square on their inner side, out to
        // the cell's edge (a single day stays round).
        if let Some((a, b)) = span.filter(|(a, b)| a != b) {
            let mid = inner.min_x() + inner.size.width / 2.0;
            let joined = if day == a {
                Rect::new((mid, inner.min_y()), (r.max_x() - mid, inner.size.height))
            } else {
                debug_assert_eq!(day, b);
                Rect::new((r.min_x(), inner.min_y()), (mid - r.min_x(), inner.size.height))
            };
            layer.quad(Quad::filled(joined, p.accent));
        }
    } else if lit {
        layer.quad(Quad::filled(inner, p.text.with_alpha(0.08)).rounded(px(radius::MD)));
    }
    if today && !is_end {
        layer.quad(
            Quad::filled(inner, Rgba::TRANSPARENT)
                .rounded(px(radius::MD))
                .bordered(ds.line().max(px(1.5)), p.accent),
        );
    }
    // The keys' day ringed — not a range's end: solid already, a ring on it would
    // set one end apart from the other.
    if keyed && !is_end {
        layer.quad(
            Quad::filled(inner, Rgba::TRANSPARENT)
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.text.with_alpha(0.5)),
        );
    }
}
