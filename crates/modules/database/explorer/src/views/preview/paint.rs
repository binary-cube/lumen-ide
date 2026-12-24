//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

impl PreviewView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        let Some(request) = self.request.clone() else { return };
        let pad = px(20.0);
        // The footer (its buttons, what it is) is the window's.
        let footer_h = px(12.0);
        let warn = request.deletes > 0;
        let warn_h = if warn { px(46.0) } else { 0.0 };
        let layer = scene.push_layer(Some(b));
        // What runs, in a code card that scrolls.
        let card = Rect::new(
            (b.min_x() + pad, b.min_y() + px(space::SM)),
            (b.size.width - 2.0 * pad, b.size.height - px(space::SM) - footer_h - warn_h),
        );
        layer.quad(
            Quad::filled(card, p.editor_background)
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.border),
        );
        let font = if request.sql { ds.code_font(-1.0) } else { ds.ui_font(type_scale::FIELD) };
        let line_h = px(22.0);
        let inner = Rect::new(
            (card.min_x() + px(14.0), card.min_y() + px(10.0)),
            (card.size.width - px(28.0), card.size.height - px(20.0)),
        );
        let content = request.lines.len() as f32 * line_h;
        self.scroll = self.scroll.clamp(0.0, (content - inner.size.height).max(0.0));
        let code = scene.push_layer(Some(inner));
        let metrics = text.metrics(&font);
        let space = text.shape_line(" ", &font).width;
        for (i, line) in request.lines.iter().enumerate() {
            let top = inner.min_y() + i as f32 * line_h - self.scroll;
            if top + line_h < inner.min_y() || top > inner.max_y() {
                continue;
            }
            let base = ui_kit::centered_baseline(top, line_h, &metrics);
            let mut x = inner.min_x();
            if !request.sql {
                let shaped = text.shape_line(&format!("• {line}"), &font);
                draw_text(code, (&shaped, (x, base), p.text));
                continue;
            }
            // Words, their keywords lit (quoted texts as they are).
            for (j, word) in line.split(' ').enumerate() {
                if j > 0 {
                    x += space;
                }
                let bare = word.trim_matches(|c: char| !c.is_ascii_alphabetic());
                let color = if KEYWORDS.contains(&bare) && !word.starts_with('\'') {
                    p.accent
                } else if word.starts_with('\'') || word.starts_with('"') {
                    p.syntax.as_ref().map_or(p.text, |s| s.string)
                } else {
                    p.text
                };
                let shaped = text.shape_line(word, &font);
                draw_text(code, (&shaped, (x, base), color));
                x += shaped.width;
            }
        }
        self.bar.paint(scene, (p, scale), (card, content + px(20.0), self.scroll));
        let layer = scene.push_layer(Some(b));
        // Rows deleted: said, and ticked first when the setting asks.
        if warn {
            let r = Rect::new((card.min_x(), card.max_y() + px(10.0)), (card.size.width, px(36.0)));
            self.paint_deletes((layer, text, ctx.icons), &ds, (r, &request));
        }
    }

    /// Rows deleted: said in a danger band `r`, ticked first when the setting asks.
    fn paint_deletes(
        &mut self,
        (layer, text, icons): (&mut render_api::Layer, &mut text_layout::TextSystem, &icons::Icons),
        ds: &Ctx<'_>,
        (r, request): (Rect, &PreviewRequest),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        ds::danger_band((layer, ds), r, radius::MD);
        let label = i18n::tr!("database.preview_deletes", count = request.deletes);
        let small = ds.ui_font(type_scale::FIELD);
        let mid = r.min_y() + r.size.height / 2.0;
        let mut x = r.min_x() + px(space::MD);
        if request.confirm {
            let state = if self.confirmed { ds::Check::On } else { ds::Check::Off };
            let check = ds::checkbox(&mut Pen { layer, text, icons, ds }, (x, mid), (state, true));
            self.hits.push((r, Hit::Confirm));
            x = check.max_x() + px(10.0);
        }
        let shaped = text.shape_line(&label, &small);
        draw_text(
            layer,
            (&shaped, (x, ds::optical_baseline(r.min_y(), r.size.height, &small)), p.danger),
        );
    }
}
