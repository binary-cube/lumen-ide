//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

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
        let font = ds.ui_font(0.0);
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
                + px(8.0);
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
        let header_font = ds.ui_font(-1.0).with_weight(Font::SEMIBOLD);
        let title_font = ds.ui_font(0.0);
        let detail_font = ds.ui_font(-1.0);
        let icon_size = px(16.0);
        let mut left_rows = MAX_ROWS;
        for group in &prompt.groups {
            if left_rows == 0 {
                break;
            }
            let base = ds::optical_baseline(y + px(8.0), px(GROUP_H - 8.0), &header_font);
            ds::draw_ellipsized(
                (layer, text),
                (&group_title(prompt, group), &header_font, p.text_muted),
                ((left, base), width),
            );
            y += px(GROUP_H);
            for work in group.items.iter().take(left_rows) {
                left_rows -= 1;
                let row = Rect::new((left, y), (width, px(ROW_H)));
                let tint = match work.impact {
                    StopImpact::LosesWork => p.warning,
                    _ => p.text_muted,
                };
                if let Some(id) = icons.id(icon(work.kind)) {
                    ui_kit::draw_icon(
                        (layer, icons),
                        (id, Rect::new((left, y + px(7.0)), (icon_size, icon_size)), tint),
                    );
                }
                let tx = left + icon_size + px(10.0);
                let room = (right - tx).max(0.0);
                let base = ds::optical_baseline(y + px(4.0), px(18.0), &title_font);
                ds::draw_ellipsized(
                    (layer, text),
                    (&title(work), &title_font, p.text),
                    ((tx, base), room),
                );
                let base = ds::optical_baseline(y + px(22.0), px(16.0), &detail_font);
                ds::draw_ellipsized(
                    (layer, text),
                    (&detail(work, now), &detail_font, p.text_muted),
                    ((tx, base), room),
                );
                if let Some(fraction) = work.progress.and_then(|w| w.fraction()) {
                    let bar = Rect::new((tx, row.max_y() - px(5.0)), (room, px(3.0)));
                    ds::ProgressBar::of(fraction).paint_bar(layer, &ds, bar);
                }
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
