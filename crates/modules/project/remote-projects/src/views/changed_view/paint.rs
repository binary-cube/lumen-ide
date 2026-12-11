//! The changed files drawn: the header, the search, the rows and the pinned day.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;

impl ChangedFiles {
    /// The search and the span's choices above the list (on one line when there's room,
    /// else the search on its own above them), how many on the right (`focused`: the view
    /// has the keyboard). Returns its height.
    pub(super) fn paint_header(
        &mut self,
        pen: &mut ui_components::ds::Pen<'_, '_>,
        (b, focused): (Rect, bool),
    ) -> f32 {
        let (layer, text, icons, ds) = (&mut *pen.layer, &mut *pen.text, pen.icons, &pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let line_h = px(HEADER_H);
        let labels: Vec<String> = Span::QUICK.iter().map(|s| s.label()).collect();
        let pick = match self.span {
            Span::Days(..) => self.span.label(),
            _ => t("remote.changed_pick"),
        };
        let chips_w: f32 =
            labels.iter().map(|l| ds::choice_width(text, ds, l) + px(6.0)).sum::<f32>()
                + px(6.0)
                + ds::choice_width(text, ds, &pick);
        let room = b.size.width - px(16.0) * 2.0;
        let one_line = px(FIELD_MIN) + px(12.0) + chips_w <= room;
        let field_w = if one_line {
            px(FIELD_MAX).min(room - chips_w - px(12.0))
        } else {
            px(FIELD_MAX * 1.5).min(room)
        };
        let first_mid = b.min_y() + line_h / 2.0;
        let h = px(28.0);
        self.field = Rect::new((b.min_x() + px(16.0), (first_mid - h / 2.0).round()), (field_w, h));
        self.paint_search(&mut Pen { layer, text, icons, ds }, focused);
        let (mut x, mid) = if one_line {
            (self.field.max_x() + px(12.0), first_mid)
        } else {
            (b.min_x() + px(16.0), first_mid + line_h)
        };
        self.chips.clear();
        for (i, (span, label)) in Span::QUICK.iter().zip(&labels).enumerate() {
            let chip = Chip::Quick(i);
            let spec = ds::ChoiceSpec {
                x,
                mid,
                label,
                selected: self.span == *span,
                hovered: self.hover == Some(chip),
            };
            let r = ds::choice(&mut Pen { layer, text, icons, ds }, spec);
            self.chips.push((r, chip));
            x = r.max_x() + px(6.0);
        }
        // The days picked (their range once chosen), on a calendar.
        let spec = ds::ChoiceSpec {
            x: x + px(6.0),
            mid,
            label: &pick,
            selected: matches!(self.span, Span::Days(..)),
            hovered: self.hover == Some(Chip::Pick) || self.picker.is_some(),
        };
        let r = ds::choice(&mut Pen { layer, text, icons, ds }, spec);
        self.chips.push((r, Chip::Pick));
        self.pick_rect = r;
        let header_h = if one_line { line_h } else { line_h * 2.0 };
        // How many, on the right (none while the first walk goes on).
        if self.read_for.is_some() {
            let count = if self.query.text().trim().is_empty() {
                tr!("remote.changed_count", count = self.shown.len())
            } else {
                tr!("remote.changed_found", found = self.shown.len(), count = self.in_span)
            };
            let small = ds.ui_font(-1.0);
            let shaped = text.shape_line(&count, &small);
            let right = b.max_x() - px(16.0);
            if right - shaped.width > r.max_x() + px(12.0) {
                let base = ds::optical_baseline(mid - line_h / 2.0, line_h, &small);
                draw_text(layer, (&shaped, (right - shaped.width, base), p.text_muted));
            }
        }
        header_h
    }

    /// The search field in `self.field`: the app's (pill, magnifier, what's typed, its ×;
    /// the caret while it has the keys and the view the keyboard: one caret in the window).
    pub(super) fn paint_search(&mut self, pen: &mut Pen<'_, '_>, focused: bool) {
        let Pen { layer, text, icons, ds } = pen.lend();
        let typing = self.typing() && focused;
        let placeholder = t("remote.changed_search");
        self.query.paint(&mut Pen { layer, text, icons, ds }, (self.field, typing), &placeholder);
    }

    /// The list: the fine line down its left side, each day's ring and name (its date
    /// beside it), its files under it — a small dot on the line, their time, icon, path (the
    /// folder faint, the name plain) and whether the server has them.
    pub(super) fn paint_rows(&mut self, ctx: &mut ViewerPaint<'_>, ds: &Ctx<'_>) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(-0.5);
        let mono = ds.code_font(-1.0);
        self.scale = ds.scale;
        let end = self.tops.last().copied().unwrap_or(0.0) + timeline::PAD_BOTTOM;
        self.max_scroll = (px(end) - self.list.size.height).max(0.0);
        self.scroll = self.scroll.min(self.max_scroll);
        let scroll = self.scroll.round();
        let rows = ctx.scene.push_layer(Some(self.list));
        let y0 = self.list.min_y() - scroll;
        let at = |logical: f32| (y0 + px(logical)).round();
        let first = timeline::item_at(&self.tops, scroll / ds.scale).unwrap_or(0);
        let lane = (self.list.min_x() + px(26.0)).round();
        let line_w = px(1.0).max(1.0);
        let faint = p.text.with_alpha(0.16);
        let today = local_time::today();
        // The times' column as wide as a time is (the code font: every one as wide).
        let time_w = ctx.text.shape_line("00:00", &mono).width;
        let (to_upload, on_server) = (t("remote.changed_to_upload"), t("remote.changed_sent"));
        // Each row's middle (a day's: under its air), where the line passes by its dot.
        let middle = |n: usize| {
            let bottom = self.tops[n + 1];
            let h = if matches!(self.items[n], Item::Day { .. }) {
                timeline::DAY_H
            } else {
                timeline::FILE_H
            };
            bottom - h / 2.0
        };
        let last = self.items.len().saturating_sub(1);
        for n in first..self.items.len() {
            let (top, bottom) = (at(self.tops[n]), at(self.tops[n + 1]));
            if top > self.list.max_y() {
                break;
            }
            let mid = at(middle(n));
            let from = if n == 0 { mid } else { top };
            let to = if n == last { mid } else { bottom };
            timeline::line(rows, (lane, (from, to)), (line_w, faint));
            let i = match self.items[n] {
                Item::Day { day, count } => {
                    let row_top = mid - px(timeline::DAY_H) / 2.0;
                    let heading = DayHeading { day, count, today, lane, top: row_top };
                    heading.paint(rows, ctx.text, ds);
                    continue;
                }
                Item::File(i) => i,
            };
            let row_h = bottom - top;
            let row = &self.rows[i];
            let r = Rect::new(
                (lane + px(12.0), top),
                (self.list.max_x() - px(6.0) - lane - px(12.0), row_h),
            );
            ds::RowHighlight::new(false, self.hovered_row == Some(i))
                .hover(ds::HoverFill::Faint(ROW_HOVER))
                .paint(rows, ds, r);
            timeline::dot(rows, (Point::new(lane, mid), px(2.0)), (None, p.text.with_alpha(0.28)));
            let mut x = lane + px(20.0);
            let time = self.stamps.get(i).map_or("", |s| s.time.as_str());
            let shaped = ctx.text.shape_line(time, &mono);
            let base = ds::optical_baseline(top, row_h, &mono);
            draw_text(rows, (&shaped, (x + time_w - shaped.width, base), p.text_muted));
            x += time_w + px(14.0);
            let name = row.path.rsplit('/').next().unwrap_or(&row.path);
            let icon = self.queries.as_ref().map_or("file", |q| q.file_icon(name).0);
            if let Some(id) = ctx.icons.id(icon) {
                let s = px(14.0);
                let at = Rect::new((x, top + (row_h - s) / 2.0), (s, s));
                ui_kit::draw_icon((rows, ctx.icons), (id, at, p.text_muted));
            }
            x += px(22.0);
            let (label, tone) = if row.sent {
                (on_server.as_str(), Tone::Neutral)
            } else {
                (to_upload.as_str(), Tone::Warning)
            };
            let badge_font = ds.ui_font(-1.5);
            let badge_w = ctx.text.shape_line(label, &badge_font).width + px(14.0);
            let right = self.list.max_x() - px(18.0);
            let room = (right - badge_w - px(12.0) - x).max(px(60.0));
            // The folder faint, the name plain (as the path is shown, shortened or not).
            let shown = ds::ellipsize_path(ctx.text, (&row.path, &font), room);
            let cut = shown.rfind('/').map_or(0, |i| i + 1);
            let base = ds::optical_baseline(top, row_h, &font);
            let folder = ctx.text.shape_line(&shown[..cut], &font);
            draw_text(rows, (&folder, (x, base), p.text_muted));
            let file = ctx.text.shape_line(&shown[cut..], &font);
            draw_text(rows, (&file, (x + folder.width, base), p.text));
            let spec = ds::BadgeSpec { label, x: right, mid, align_right: true, tone };
            ds::badge(&mut Pen { layer: rows, text: ctx.text, icons: ctx.icons, ds }, spec);
        }
        // On a layer of its own: over the rows' words, not only their quads.
        let pinned = ctx.scene.push_layer(Some(self.list));
        self.paint_pinned_day(
            &mut Pen { layer: pinned, text: ctx.text, icons: ctx.icons, ds },
            (lane, line_w, today),
        );
        let content = self.max_scroll + self.list.size.height;
        self.bar.paint(ctx.scene, (p, ctx.scale), (self.list, content, scroll));
    }

    /// The day being scrolled through, pinned at the list's top once its own heading has
    /// gone above it (its files still passing under it); the next day's heading, coming up,
    /// pushes it out.
    pub(super) fn paint_pinned_day(
        &self,
        pen: &mut Pen<'_, '_>,
        (lane, line_w, today): (f32, f32, Date),
    ) {
        let Pen { layer, text, ds, .. } = pen.lend();
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let scroll = self.scroll.round() / ds.scale;
        let Some(pinned) = timeline::pinned(&self.items, &self.tops, scroll) else { return };
        let Item::Day { day, count } = self.items[pinned.day] else { return };
        let h = px(timeline::DAY_H);
        let top = (self.list.min_y() - px(pinned.pushed)).round();
        let band = Rect::new((self.list.min_x(), top), (self.list.size.width, h));
        layer.quad(Quad::filled(band, p.editor_background));
        // The line passes behind it, as it does behind every heading.
        timeline::line(
            layer,
            (lane, (band.min_y(), band.max_y())),
            (line_w, p.text.with_alpha(0.16)),
        );
        DayHeading { day, count, today, lane, top }.paint(layer, text, ds);
        ds::divider_card((layer, ds), (band.min_x(), band.max_x()), band.max_y() - ds.line());
    }
}

impl ChangedFiles {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.waker.clone_from(&ctx.waker);
        }
        // Only while it's shown: the files read for the span, again after they changed.
        self.take_read();
        self.read_if_needed();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        #[cfg(feature = "snapshot")]
        let remote = self.sample || self.project.and_then(crate::session::session).is_some();
        #[cfg(not(feature = "snapshot"))]
        let remote = self.project.and_then(crate::session::session).is_some();
        if !remote {
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                b,
                (&t("remote.not_remote"), None),
            );
            return;
        }
        // What was read for this span, still in it (a span up to now moves on), searched.
        let span_rows = if self.read_for == Some(self.span) {
            in_span(&self.rows, self.span, now())
        } else {
            Vec::new()
        };
        self.make_list(span_rows);
        let mut pen = ui_components::ds::Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
        let header_h = self.paint_header(&mut pen, (b, ctx.focused));
        ds::divider_card((layer, &ds), (b.min_x(), b.max_x()), b.min_y() + header_h);
        self.list =
            Rect::new((b.min_x(), b.min_y() + header_h), (b.size.width, b.size.height - header_h));
        if self.read_for != Some(self.span) {
            let label = t("remote.changed_reading");
            let at = self.list.min_y() + px(24.0);
            ds::loader(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (self.list.min_x() + px(16.0), at),
                &ds::Loader::with_text(&label),
            );
        } else if self.shown.is_empty() {
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                self.list,
                (&t("remote.changed_none"), None),
            );
        } else {
            self.paint_rows(&mut ctx, &ds);
        }
        // The calendar, over everything.
        if let Some(picker) = &mut self.picker {
            picker.paint(
                &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
                self.pick_rect,
                b,
            );
        }
    }
}
