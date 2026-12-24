//! The changed files drawn: the header, the search, the rows and the pinned day.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The header's choices (logical pixels): between them, their height.
const CHOICE_GAP: f32 = 6.0;
const CHOICE_H: f32 = 28.0;
/// The timeline (logical pixels): its lane's place, its line (a logical pixel, at least a
/// physical one); a file's dot, a row's end, after its time, its icon and the room it takes,
/// its badge's room, its right edge, its name's least room; the lane's ink and a file's dot's
/// (of the text's color).
const LANE_X: f32 = 26.0;
const HAIRLINE: f32 = 1.0;
const FILE_DOT_R: f32 = 2.0;
const ROW_END: f32 = 6.0;
const TIME_GAP: f32 = 14.0;
const ICON: f32 = 14.0;
const ICON_ROOM: f32 = 22.0;
const BADGE_ROOM: f32 = 14.0;
const ROW_RIGHT: f32 = 18.0;
const NAME_LEAST: f32 = 60.0;
const LANE_INK: f32 = 0.16;
const FILE_DOT_INK: f32 = 0.28;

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
            labels.iter().map(|l| ds::choice_width(text, ds, l) + px(CHOICE_GAP)).sum::<f32>()
                + px(CHOICE_GAP)
                + ds::choice_width(text, ds, &pick);
        let room = b.size.width - px(space::LG) * 2.0;
        let one_line = px(FIELD_MIN) + px(space::MD) + chips_w <= room;
        let field_w = if one_line {
            px(FIELD_MAX).min(room - chips_w - px(space::MD))
        } else {
            px(FIELD_MAX * 1.5).min(room)
        };
        let first_mid = b.min_y() + line_h / 2.0;
        let h = px(CHOICE_H);
        self.field =
            Rect::new((b.min_x() + px(space::LG), (first_mid - h / 2.0).round()), (field_w, h));
        self.paint_search(&mut Pen { layer, text, icons, ds }, focused);
        let (mut x, mid) = if one_line {
            (self.field.max_x() + px(space::MD), first_mid)
        } else {
            (b.min_x() + px(space::LG), first_mid + line_h)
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
            x = r.max_x() + px(CHOICE_GAP);
        }
        // The days picked (their range once chosen), on a calendar.
        let spec = ds::ChoiceSpec {
            x: x + px(CHOICE_GAP),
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
            let small = ds.ui_font(type_scale::SECONDARY);
            let shaped = text.shape_line(&count, &small);
            let right = b.max_x() - px(space::LG);
            if right - shaped.width > r.max_x() + px(space::MD) {
                let base = ds::optical_baseline(mid - line_h / 2.0, line_h, &small);
                draw_text(layer, (&shaped, (right - shaped.width, base), p.text_muted));
            }
        }
        header_h
    }

    /// The search field in `self.field`: the app's (pill, magnifier, what's typed, its ×;
    /// the caret while it has the keys and the view the keyboard: one caret in the window).
    pub(super) fn paint_search(&mut self, pen: &mut Pen<'_, '_>, focused: bool) {
        let typing = self.typing() && focused;
        let placeholder = t("remote.changed_search");
        self.query.paint(pen, (self.field, typing), &placeholder);
    }

    /// The list: the fine line down its left side, each day's ring and name (its date
    /// beside it), its files under it — a small dot on the line, their time, icon, path (the
    /// folder faint, the name plain) and whether the server has them.
    pub(super) fn paint_rows(&mut self, ctx: &mut ViewerPaint<'_>, ds: &Ctx<'_>) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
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
        let lane = (self.list.min_x() + px(LANE_X)).round();
        let line_w = px(HAIRLINE).max(1.0);
        let faint = p.text.with_alpha(LANE_INK);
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
            let pen = &mut Pen { layer: rows, text: ctx.text, icons: ctx.icons, ds };
            self.paint_changed_file(
                pen,
                (i, (top, bottom), mid),
                (lane, time_w, (&to_upload, &on_server)),
            );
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

    /// File row `i` between `top` and `bottom` (its middle `mid`, by the line at `lane`): a
    /// small dot on the line, its time (in a column `time_w` wide), its icon, its path (the
    /// folder faint, the name plain), whether the server has it.
    fn paint_changed_file(
        &self,
        pen: &mut Pen<'_, '_>,
        (i, (top, bottom), mid): (usize, (f32, f32), f32),
        (lane, time_w, (to_upload, on_server)): (f32, f32, (&str, &str)),
    ) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let font = ds.ui_font(type_scale::FIELD);
        let mono = ds.code_font(-1.0);
        let row_h = bottom - top;
        let row = &self.rows[i];
        let r = Rect::new(
            (lane + px(space::MD), top),
            (self.list.max_x() - px(ROW_END) - lane - px(space::MD), row_h),
        );
        ds::RowHighlight::new(false, self.hovered_row == Some(i))
            .hover(ds::HoverFill::Faint(ROW_HOVER))
            .paint(&mut *pen.layer, ds, r);
        timeline::dot(
            &mut *pen.layer,
            (Point::new(lane, mid), px(FILE_DOT_R)),
            (None, p.text.with_alpha(FILE_DOT_INK)),
        );
        let mut x = lane + px(TEXT_X);
        let time = self.stamps.get(i).map_or("", |s| s.time.as_str());
        let shaped = pen.text.shape_line(time, &mono);
        let base = ds::optical_baseline(top, row_h, &mono);
        draw_text(pen.layer, (&shaped, (x + time_w - shaped.width, base), p.text_muted));
        x += time_w + px(TIME_GAP);
        let name = row.path.rsplit('/').next().unwrap_or(&row.path);
        let icon = self.queries.as_ref().map_or("file", |q| q.file_icon(name).0);
        if let Some(id) = pen.icons.id(icon) {
            let s = px(ICON);
            let at = Rect::new((x, top + (row_h - s) / 2.0), (s, s));
            ui_kit::draw_icon((&mut *pen.layer, pen.icons), (id, at, p.text_muted));
        }
        x += px(ICON_ROOM);
        let (label, tone) =
            if row.sent { (on_server, Tone::Neutral) } else { (to_upload, Tone::Warning) };
        let badge_font = ds.ui_font(type_scale::LABEL);
        let badge_w = pen.text.shape_line(label, &badge_font).width + px(BADGE_ROOM);
        let right = self.list.max_x() - px(ROW_RIGHT);
        let room = (right - badge_w - px(space::MD) - x).max(px(NAME_LEAST));
        // The folder faint, the name plain (as the path is shown, shortened or not).
        let shown = ds::ellipsize_path(pen.text, (&row.path, &font), room);
        let cut = shown.rfind('/').map_or(0, |i| i + 1);
        let base = ds::optical_baseline(top, row_h, &font);
        let folder = pen.text.shape_line(&shown[..cut], &font);
        draw_text(pen.layer, (&folder, (x, base), p.text_muted));
        let file = pen.text.shape_line(&shown[cut..], &font);
        draw_text(pen.layer, (&file, (x + folder.width, base), p.text));
        ds::Badge::new(label).tone(tone).paint_right(pen, right, mid);
    }

    /// The day being scrolled through, pinned at the list's top once its own heading has
    /// gone above it (its files still passing under it); the next day's heading, coming up,
    /// pushes it out.
    pub(super) fn paint_pinned_day(
        &self,
        pen: &mut Pen<'_, '_>,
        (lane, line_w, today): (f32, f32, Date),
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let scroll = self.scroll.round() / ds.scale;
        let Some(pinned) = timeline::pinned(&self.items, &self.tops, scroll) else { return };
        let Item::Day { day, count } = self.items[pinned.day] else { return };
        let h = px(timeline::DAY_H);
        let top = (self.list.min_y() - px(pinned.pushed)).round();
        let band = Rect::new((self.list.min_x(), top), (self.list.size.width, h));
        pen.layer.quad(Quad::filled(band, p.editor_background));
        // The line passes behind it, as it does behind every heading.
        timeline::line(
            pen.layer,
            (lane, (band.min_y(), band.max_y())),
            (line_w, p.text.with_alpha(LANE_INK)),
        );
        DayHeading { day, count, today, lane, top }.paint(pen.layer, pen.text, ds);
        ds::Divider::across((band.min_x(), band.max_x()), band.max_y() - ds.line())
            .card()
            .paint((pen.layer, ds));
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
        ds::Divider::across((b.min_x(), b.max_x()), b.min_y() + header_h)
            .card()
            .paint((layer, &ds));
        self.list =
            Rect::new((b.min_x(), b.min_y() + header_h), (b.size.width, b.size.height - header_h));
        if self.read_for != Some(self.span) {
            let label = t("remote.changed_reading");
            let at = self.list.min_y() + px(space::XL);
            ds::loader(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (self.list.min_x() + px(space::LG), at),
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
