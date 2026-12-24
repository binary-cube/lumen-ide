//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// A work's row (logical pixels): its icon, below the row's top and the room after it; its
/// title's line; its detail's, below the top; its progress bar, above the row's bottom.
const WORK_ICON: f32 = 16.0;
const WORK_ICON_TOP: f32 = 7.0;
const WORK_ICON_GAP: f32 = 10.0;
const TITLE_H: f32 = 18.0;
const DETAIL_TOP: f32 = 22.0;
const DETAIL_H: f32 = 16.0;
const BAR_UP: f32 = 5.0;
const BAR_H: f32 = 3.0;

impl RunningView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.scale = ctx.scale;
        if let Some(stopping) = self.prompt.as_ref().and_then(|p| p.stopping.as_ref()) {
            self.scroll = self.scroll.clamp(0.0, crate::stopping::max_scroll(stopping));
            crate::stopping::paint(ctx, (stopping, self.scroll), &mut self.bar);
            return;
        }
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let Some(prompt) = &self.prompt else { return };
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        let left = b.min_x() + px(PAD);
        let right = b.max_x() - px(PAD);
        let width = (right - left).max(0.0);
        let now = kernel::time::now();
        // What closing does (or that it waits).
        let font = ds.ui_font(type_scale::BODY);
        let mut y = b.min_y() + px(TOP);
        let mut x = left;
        if prompt.waiting {
            let mid = y + px(LINE_H) / 2.0;
            x += ds::loader(
                &mut Pen { layer, text, icons, ds: &ds },
                (left, mid),
                &ds::Loader::default(),
            )
            .size
            .width
                + px(space::SM);
        }
        let lines = ds::wrap(text, (&intro(prompt), &font), (right - x, INTRO_LINES));
        let intro_lines = lines.len().max(1);
        for line in lines {
            let base = ds::optical_baseline(y, px(LINE_H), &font);
            draw_text(layer, (&text.shape_line(&line, &font), (x.round(), base), p.text_muted));
            y += px(LINE_H);
        }
        y = b.min_y() + px(TOP + LINE_H * intro_lines as f32 + ds::space::MD);
        // The work, by project and module.
        let header_font = ds.ui_font(type_scale::SECONDARY).with_weight(Font::SEMIBOLD);
        let detail_font = ds.ui_font(type_scale::SECONDARY);
        let mut left_rows = MAX_ROWS;
        for group in &prompt.groups {
            if left_rows == 0 {
                break;
            }
            let base = ds::optical_baseline(y + px(space::SM), px(GROUP_H - 8.0), &header_font);
            ds::draw_ellipsized(
                (layer, text),
                (&group_title(prompt, group), &header_font, p.text_muted),
                ((left, base), width),
            );
            y += px(GROUP_H);
            for work in group.items.iter().take(left_rows) {
                left_rows -= 1;
                paint_work(&mut Pen { layer, text, icons, ds: &ds }, work, ((left, right), y, now));
                y += px(ROW_H);
            }
        }
        let (_, more) = self.shown();
        if more > 0 {
            let base = ds::optical_baseline(y, px(MORE_H), &detail_font);
            let line = text.shape_line(&tr!("running.more", count = more), &detail_font);
            draw_text(layer, (&line, (left.round(), base), p.text_muted));
        }
        self.intro_lines = Some(intro_lines);
    }
}

/// A work's row at `y` between `left` and `right`: its icon (tinted when stopping it loses
/// work), its title, its detail (as of `now`), its progress when it says one.
fn paint_work(
    pen: &mut Pen<'_, '_>,
    work: &RunningWork,
    ((left, right), y, now): ((f32, f32), f32, Instant),
) {
    let ds = pen.ds;
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let width = (right - left).max(0.0);
    let title_font = ds.ui_font(type_scale::BODY);
    let detail_font = ds.ui_font(type_scale::SECONDARY);
    let icon_size = px(WORK_ICON);
    let row = Rect::new((left, y), (width, px(ROW_H)));
    let tint = match work.impact {
        StopImpact::LosesWork => p.warning,
        _ => p.text_muted,
    };
    if let Some(id) = pen.icons.id(icon(work.kind)) {
        ui_kit::draw_icon(
            (pen.layer, pen.icons),
            (id, Rect::new((left, y + px(WORK_ICON_TOP)), (icon_size, icon_size)), tint),
        );
    }
    let tx = left + icon_size + px(WORK_ICON_GAP);
    let room = (right - tx).max(0.0);
    let base = ds::optical_baseline(y + px(space::XS), px(TITLE_H), &title_font);
    ds::draw_ellipsized(
        (pen.layer, pen.text),
        (&title(work), &title_font, p.text),
        ((tx, base), room),
    );
    let base = ds::optical_baseline(y + px(DETAIL_TOP), px(DETAIL_H), &detail_font);
    ds::draw_ellipsized(
        (pen.layer, pen.text),
        (&detail(work, now), &detail_font, p.text_muted),
        ((tx, base), room),
    );
    if let Some(fraction) = work.progress.and_then(|w| w.fraction()) {
        let bar = Rect::new((tx, row.max_y() - px(BAR_UP)), (room, px(BAR_H)));
        ds::ProgressBar::of(fraction).paint_bar(pen.layer, pen.ds, bar);
    }
}
