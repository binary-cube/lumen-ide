//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::dialog_field::{DIALOG_PAD, NOTE_H};

/// Above the notes (logical pixels); the files' box: its ground (of the text's color), its
/// border (a logical pixel, at least a physical one).
const NOTES_TOP: f32 = 6.0;
const LIST_FILL: f32 = 0.03;
const HAIRLINE: f32 = 1.0;

impl SwitchDialog {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.write.set_waker(&ctx.waker);
        }
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.badges.clear();
        let Some(r) = self.request.clone() else { return };
        let pad = px(DIALOG_PAD);
        let layer = scene.push_layer(Some(b));
        let small = ds.ui_font(type_scale::SECONDARY);
        // What happens, or what git answered.
        let (note, color) = match self.write.model().failed() {
            Some(failed) => (failed.to_owned(), p.danger),
            None => (t("git.switch_blocked_note"), p.text_muted),
        };
        let width = b.size.width - 2.0 * pad;
        let lines = ds::wrap(text, (&note, &small), (width, 2));
        let mut y = b.min_y() + px(NOTES_TOP);
        for line in &lines {
            let shaped = text.shape_line(line, &small);
            draw_text(
                layer,
                (&shaped, (b.min_x() + pad, ds::optical_baseline(y, px(NOTE_H), &small)), color),
            );
            y += px(NOTE_H);
        }
        y += px(space::SM);
        // The files, in a box that scrolls.
        let rows = r.files.len().clamp(1, ROWS_SHOWN) as f32;
        let list = Rect::new((b.min_x() + pad, y), (width, rows * px(ROW_H) + px(space::SM)));
        layer.quad(
            render_api::Quad::filled(list, p.text.with_alpha(LIST_FILL))
                .rounded(px(ds::radius::MD))
                .bordered(px(HAIRLINE).max(1.0), p.card_border),
        );
        self.list = list;
        let content = self.content() * scale + px(space::SM);
        self.bounds = b;
        self.max_scroll = (content - list.size.height).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);
        let rows_layer = scene.push_layer(Some(list));
        for (i, file) in r.files.iter().enumerate() {
            let top = list.min_y() + px(space::XS) + i as f32 * px(ROW_H) - self.scroll;
            if top + px(ROW_H) < list.min_y() || top > list.max_y() {
                continue;
            }
            let row = Rect::new(
                (list.min_x() + px(space::SM), top),
                (list.size.width - px(space::LG), px(ROW_H)),
            );
            let side = px(ds::CHANGE_BADGE);
            let badge = Rect::new(
                (row.min_x().round(), (row.min_y() + (row.size.height - side) / 2.0).round()),
                (side, side),
            );
            let state = crate::views::files_tree::change_state(file.state);
            ds::change_badge((rows_layer, icons, &ds), badge, state);
            self.badges.push((badge.intersect(&list).unwrap_or_default(), file.state));
            let line = Rect::new(
                (badge.max_x() + px(space::XS), row.min_y()),
                (row.size.width - side, row.size.height),
            );
            let path = file.path.as_str();
            let color = p.text_muted;
            ds::file_row(
                &mut Pen { layer: rows_layer, text, icons, ds: &ds },
                line,
                ds::FileRow { path, mark: "", color, tag: None },
            );
        }
        self.bar.set_auto_hiding(true);
        self.bar.paint(scene, (p, scale), (list, content, self.scroll));
    }
}
