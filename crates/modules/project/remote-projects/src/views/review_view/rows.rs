//! The review drawn: the check for all, each transfer's row laid out with its conflict, the footer.

use super::*;
use std::sync::atomic::Ordering;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The review's rows (logical pixels): "check all" (its line, its label after the box), a
/// row's right edge, an action's room besides its label and between actions, a reason's
/// badge's room, the checkbox's and the icon's columns, the path's least room, a row and a
/// conflict's, a row's inset, its icon; applying (its text's room kept, half its height, its
/// bar); the list's ground (of the editor's).
const CHECK_ALL_H: f32 = 30.0;
const CHECK_GAP: f32 = 10.0;
const ROW_RIGHT: f32 = 14.0;
const ACTION_ROOM: f32 = 28.0;
const ACTION_GAP: f32 = 6.0;
const BADGE_ROOM: f32 = 14.0;
const CHECK_COL: f32 = 18.0;
const ICON_COL: f32 = 38.0;
const PATH_LEAST: f32 = 160.0;
const ROW_H: f32 = 38.0;
const CONFLICT_ROW_H: f32 = 70.0;
const ROW_INSET: f32 = 1.0;
const ICON: f32 = 15.0;
const APPLYING_ROOM: f32 = 30.0;
const APPLYING_HALF: f32 = 9.0;
const APPLYING_BAR_H: f32 = 4.0;
const LIST_GROUND: f32 = 0.5;

impl TransferReview {
    /// "Select all" and "All removals" (when there are any) from `x0`, on the line at `top`:
    /// checked, unchecked or partly, as the rows they stand for. Only while reviewing.
    pub(super) fn paint_check_all(&mut self, pen: Pen<'_, '_>, x0: f32, top: f32) {
        let Pen { layer, text, icons, ds } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let (line_h, font) = (px(CHECK_ALL_H), ds.ui_font(type_scale::FIELD));
        let mid = top + line_h / 2.0;
        let enabled = *self.phase() == Phase::Review;
        let removals = self.checked_of(Reach::Removals);
        let mut x = x0;
        for (key, (on, all), hit) in [
            ("remote.review_check_all", self.checked_of(Reach::Every), Hit::CheckAll),
            ("remote.review_check_removals", removals, Hit::CheckRemovals),
        ] {
            if all == 0 {
                continue;
            }
            let label = format!("{} ({on} / {all})", t(key));
            let shaped = text.shape_line(&label, &font);
            let w = px(space::SM) + px(space::LG) + px(CHECK_GAP) + shaped.width + px(space::MD);
            let r = Rect::new((x, top), (w.round(), line_h));
            let hovered = enabled && self.hover == Some(hit);
            ds::RowHighlight::new(false, hovered)
                .hover(ds::HoverFill::Faint(ROW_HOVER))
                .paint(layer, ds, r);
            let check = ds::Checkbox::new(Check::of(on, all))
                .enabled(enabled)
                .hovered(hovered)
                .paint(&mut Pen { layer, text, icons, ds }, (x + px(space::SM), mid));
            let color = if enabled { p.text } else { p.text_muted };
            draw_text(
                layer,
                (
                    &shaped,
                    (check.max_x() + px(CHECK_GAP), ds::optical_baseline(top, line_h, &font)),
                    color,
                ),
            );
            if enabled {
                self.hits.push((r, hit));
            }
            x = r.max_x() + px(space::MD);
        }
    }

    /// The changes: checked, which way, the path, why; a conflict's side and "Compare".
    pub(super) fn paint_rows(&mut self, pen: &mut ScenePen<'_, '_>, column: Column, list: Rect) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        let p = ds.palette;
        let rows = self.row_layout((text, ds), column, list);
        let row_h = rows.row_h;
        self.max_scroll = (self.rows().len() as f32 * row_h - list.size.height).max(0.0);
        // The highlighted row stays in sight (once, when it moves: the wheel stays free).
        if let Some(h) = self.highlight.filter(|h| Some(*h) != self.shown) {
            let top = h as f32 * row_h;
            self.scroll = self.scroll.min(top).max(top + row_h - list.size.height);
            self.shown = Some(h);
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);
        let layer = scene.push_layer(Some(list));
        let mut pen = Pen { layer, text, icons, ds };
        let first = (self.scroll / row_h) as usize;
        let visible = (list.size.height / row_h) as usize + 2;
        for i in first..(first + visible).min(self.rows().len()) {
            self.paint_row(pen.lend(), &rows, i);
        }
        // More above / below: faded edges with a chevron.
        let hints = scene.push_layer(Some(list));
        ds::scroll_hints(
            (hints, icons, ds),
            ds::ScrollHintsSpec {
                area: list,
                axis: ds::Axis::Vertical,
                before: self.scroll > 0.5,
                after: self.scroll < self.max_scroll - 0.5,
                background: p.editor_background,
                chip: true,
            },
        );
        let content = self.max_scroll + list.size.height;
        // Locked while transferring: veiled.
        if *self.phase() == Phase::Applying {
            scene
                .push_layer(Some(list))
                .quad(Quad::filled(list, p.editor_background.with_alpha(LIST_GROUND)));
        }
        self.bar.paint(scene, (p, ds.scale), (list, content, self.scroll.round()));
    }

    /// How the rows are laid out: the conflict's controls (the same on every row) and their
    /// width, from the right edge (the scrollbar's room kept), on one line or under the path.
    pub(super) fn row_layout(
        &self,
        (text, ds): (&mut text_layout::TextSystem, &Ctx<'_>),
        column: Column,
        list: Rect,
    ) -> RowLayout {
        let Column { x0, width } = column;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::FIELD);
        let badge_font = ds.ui_font(type_scale::LABEL);
        let right = x0 + width - px(ROW_RIGHT);
        let (server_label, mine_label, compare_label) =
            (t("remote.take_server"), t("remote.take_mine"), t("remote.compare"));
        let pill = |text: &mut text_layout::TextSystem, label: &str| {
            (text.shape_line(label, &ds.ui_font(type_scale::BODY)).width + px(ACTION_ROOM)).round()
        };
        let compare_w = text.shape_line(&compare_label, &font).width + px(space::LG);
        let controls_w = pill(text, &server_label)
            + px(ACTION_GAP)
            + pill(text, &mine_label)
            + px(space::MD)
            + compare_w;
        let widest_reason = self
            .rows()
            .iter()
            .map(|r| text.shape_line(&reason(&r.change).0, &badge_font).width + px(BADGE_ROOM))
            .fold(0.0_f32, f32::max);
        let any_conflict = self.rows().iter().any(|r| r.change.conflict);
        // Narrow: a conflict's controls go under its path (two lines a row), nothing past
        // the edge.
        let path_x = x0 + px(space::SM) + px(CHECK_COL) + px(ICON_COL);
        let one_line = path_x
            + px(PATH_LEAST)
            + widest_reason
            + px(space::LG)
            + if any_conflict { controls_w + px(space::LG) } else { 0.0 }
            <= right;
        let row_h = if one_line || !any_conflict { px(ROW_H) } else { px(CONFLICT_ROW_H) };
        RowLayout {
            column,
            list,
            font,
            badge_font,
            right,
            server_label,
            mine_label,
            compare_label,
            compare_w,
            controls_w,
            path_x,
            one_line,
            row_h,
            line_h: px(ROW_H),
        }
    }

    /// A change's row: its tint, checkbox, direction, why and path, then its conflict's
    /// controls.
    pub(super) fn paint_row(&mut self, pen: Pen<'_, '_>, rows: &RowLayout, i: usize) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = rows.column;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let (font, badge_font, right, line_h) =
            (&rows.font, &rows.badge_font, rows.right, rows.line_h);
        let row = &self.review.model().rows.get()[i];
        let top = rows.list.min_y() + i as f32 * rows.row_h - self.scroll.round();
        let mid = top + line_h / 2.0;
        let r = Rect::new((x0, top + px(ROW_INSET)), (width, rows.row_h - px(ROW_INSET * 2.0)));
        // The whole line: selected in the accent, under the mouse in a light tint.
        let lit =
            matches!(self.hover, Some(Hit::Check(h) | Hit::Take(h, _) | Hit::Compare(h)) if h == i);
        ds::RowHighlight::new(self.highlight == Some(i), lit)
            .hover(ds::HoverFill::Faint(ROW_HOVER))
            .paint(layer, ds, r);
        let state = if row.change.chosen { Check::On } else { Check::Off };
        let on_check = matches!(self.hover, Some(Hit::Check(h)) if h == i);
        let check = ds::Checkbox::new(state)
            .hovered(on_check)
            .paint(&mut Pen { layer, text, icons, ds }, (x0 + px(space::SM), mid));
        let area = Rect::new(
            (check.min_x() - px(space::XS), check.min_y() - px(space::XS)),
            (check.size.width + px(space::SM), check.size.height + px(space::SM)),
        );
        // The line checks too (its controls, pushed after, win).
        push_row_hit(&mut self.hits, (r, rows.list), Hit::Check(i));
        push_row_hit(&mut self.hits, (area, rows.list), Hit::Check(i));
        let color = match row.change.action {
            Action::Download => p.vcs_added,
            Action::Upload => p.accent,
            Action::DeleteLocal | Action::DeleteRemote => p.vcs_deleted,
        };
        if let Some(id) = icons.id(action_icon(row.change.action)) {
            let s = px(ICON);
            let ir = Rect::new((check.max_x() + px(space::MD), mid - s / 2.0), (s, s));
            ui_kit::draw_icon((layer, icons), (id, ir, color));
        }
        // On one line: path · why · controls (right-aligned); else the controls below.
        let on_line = row.change.conflict && rows.one_line;
        let controls_x = if on_line { right - rows.controls_w } else { right };
        let (why, tone) = reason(&row.change);
        let reason_w = text.shape_line(&why, badge_font).width + px(BADGE_ROOM);
        let reason_right = if on_line { controls_x - px(space::LG) } else { right };
        ds::Badge::new(&why).tone(tone).paint_right(
            &mut Pen { layer, text, icons, ds },
            reason_right,
            mid,
        );
        let path = ds::ellipsize_start(
            text,
            (&row.change.path, font),
            (reason_right - reason_w - px(space::MD) - rows.path_x).max(0.0),
        );
        let shaped = text.shape_line(&path, font);
        let path_color = if row.change.chosen { p.text } else { p.text_muted };
        draw_text(
            layer,
            (&shaped, (rows.path_x, ds::optical_baseline(top, line_h, font)), path_color),
        );
        if row.change.conflict {
            let (x, controls_mid) = if rows.one_line {
                (controls_x, mid)
            } else {
                (rows.path_x, top + line_h + px(space::MD))
            };
            self.paint_conflict(Pen { layer, text, icons, ds }, (rows, i), (x, controls_mid));
        }
    }

    /// A conflict's controls from `x`, around `mid`: which copy wins (chosen only once
    /// decided), and "Compare" when both texts are known.
    pub(super) fn paint_conflict(
        &mut self,
        pen: Pen<'_, '_>,
        (rows, i): (&RowLayout, usize),
        (mut x, mid): (f32, f32),
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let px = |v: f32| ds.px(v);
        let row = &self.review.model().rows.get()[i];
        let server = row.change.chosen
            && matches!(row.change.action, Action::Download | Action::DeleteLocal);
        let mine = row.change.chosen && !server;
        for (label, on, side) in
            [(&rows.server_label, server, true), (&rows.mine_label, mine, false)]
        {
            let hit = Hit::Take(i, side);
            let pill = ds::choice(
                &mut Pen { layer, text, icons, ds },
                ds::ChoiceSpec { x, mid, label, selected: on, hovered: self.hover == Some(hit) },
            );
            push_row_hit(&mut self.hits, (pill, rows.list), hit);
            x = pill.max_x() + px(ACTION_GAP);
        }
        if row.texts.is_some() && workbench_model::presence::compare() {
            let link_h = px(button_size::LARGE);
            let link =
                Rect::new((x + px(ACTION_GAP), mid - link_h / 2.0), (rows.compare_w, link_h));
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .label(&rows.compare_label)
                .tone(Tone::Accent)
                .hovered(self.hover == Some(Hit::Compare(i)));
            ds::button(&mut Pen { layer, text, icons, ds }, link, spec);
            push_row_hit(&mut self.hits, (link, rows.list), Hit::Compare(i));
        }
    }

    pub(super) fn paint_footer(&mut self, pen: &mut ScenePen<'_, '_>, column: Column, foot: Rect) {
        let (icons, ds) = (pen.icons, pen.ds);
        let Column { x0, width } = column;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let footer_h = foot.size.height;
        let layer = pen.scene.push_layer(Some(foot));
        ds::Divider::across((foot.min_x(), foot.max_x()), foot.min_y()).card().paint((layer, ds));
        let mid = foot.min_y() + footer_h / 2.0;
        // As the wizard's: as wide as their label, not wider.
        let button_h = px(ds::BUTTON_H);
        let (label, enabled) = match &self.phase() {
            Phase::Review => (
                tr!("remote.review_apply", count = self.review.model().chosen()),
                self.review.model().chosen() > 0,
            ),
            Phase::Planning | Phase::Applying => (t("remote.review_apply_plain"), false),
            Phase::Done { .. } | Phase::Failed(_) => (t("remote.review_close"), true),
        };
        let main_w = ds::primary_width(pen.text, ds, &[&label]);
        let main = Rect::new((x0 + width - main_w, mid - button_h / 2.0), (main_w, button_h));
        ds::primary_button(
            &mut Pen { layer, text: pen.text, icons, ds },
            (main, &label),
            (enabled, self.hover == Some(Hit::Apply)),
        );
        self.hits.push((main, Hit::Apply));
        let mut right = main.min_x() - px(space::MD);
        // Before: give up; while transferring: stop it.
        let second = match self.phase() {
            Phase::Review | Phase::Planning => Some((t("remote.review_cancel"), Hit::Close)),
            Phase::Applying if self.review.model().stopping() => {
                Some((t("remote.review_stopping"), Hit::Stop))
            }
            Phase::Applying => Some((t("remote.review_stop"), Hit::Stop)),
            _ => None,
        };
        if let Some((label, hit)) = second {
            // Stopping a transfer can't be undone: in the danger color.
            let kind = if hit == Hit::Stop { ButtonKind::Danger } else { ButtonKind::Secondary };
            let spec = ButtonSpec::new(kind).label(&label).hovered(self.hover == Some(hit));
            let w = ds::button_width((pen.text, ds), &spec, button_h);
            let button = Rect::new((right - w, main.min_y()), (w, button_h));
            ds::button(&mut Pen { layer, text: pen.text, icons, ds }, button, spec);
            self.hits.push((button, hit));
            right = button.min_x() - px(space::MD);
        }
        let room = (right - x0).max(0.0);
        let small = ds.ui_font(type_scale::FIELD);
        match &self.phase() {
            Phase::Applying => {
                self.paint_applying(&mut Pen { layer, text: pen.text, icons, ds }, (x0, mid, room));
            }
            Phase::Done { done, failed, stopped } => {
                let (message, color) = if *stopped {
                    (tr!("remote.review_stopped", count = *done), p.warning)
                } else if *failed == 0 {
                    (tr!("remote.review_done", count = *done), p.accent)
                } else {
                    (tr!("remote.review_done_failed", count = *done, failed = *failed), p.danger)
                };
                let message = ds::ellipsize(pen.text, (&message, &small), room);
                let shaped = pen.text.shape_line(&message, &small);
                draw_text(
                    layer,
                    (&shaped, (x0, ds::optical_baseline(foot.min_y(), footer_h, &small)), color),
                );
            }
            _ => {}
        }
    }

    /// The transfer under way, from `x0` in `room` around `mid`: files and bytes (the bar
    /// follows the bytes; nothing to move: the files).
    fn paint_applying(&self, pen: &mut Pen<'_, '_>, (x0, mid, room): (f32, f32, f32)) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let small = ds.ui_font(type_scale::FIELD);
        // Files and bytes (the bar follows the bytes; nothing to move: the files).
        let (done, total) = (
            self.review.model().progress.0.load(Ordering::Relaxed),
            self.review.model().progress.1.load(Ordering::Relaxed),
        );
        let (moved, size) = (
            self.review.model().bytes.0.load(Ordering::Relaxed),
            self.review.model().bytes.1.load(Ordering::Relaxed),
        );
        let mut label = tr!("remote.review_applying", done = done, total = total);
        if size > 0 {
            let (moved, size) = (i18n::bytes(moved.min(size)), i18n::bytes(size));
            label = format!("{label} · {moved} / {size}");
        }
        let fraction = if size > 0 {
            Some(moved as f32 / size as f32)
        } else if total > 0 {
            Some(done as f32 / total as f32)
        } else {
            None
        };
        let label = ds::ellipsize(pen.text, (&label, &small), room - px(APPLYING_ROOM));
        ds::loader(&mut pen.lend(), (x0, mid - px(APPLYING_HALF)), &ds::Loader::with_text(&label));
        let bar = Rect::new(
            (x0, mid + px(APPLYING_HALF)),
            ((room - px(space::MD)).max(0.0), px(APPLYING_BAR_H)),
        );
        ds::ProgressBar::from(fraction).paint_bar(&mut *pen.layer, ds, bar);
    }
}
