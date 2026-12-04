//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;

impl CommitView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.waker.clone_from(&ctx.waker);
        }
        self.hits.clear();
        self.badges.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        // Rounded like the editor's card it fills (its bottom corners show).
        let card = Quad::filled(b, p.editor_background).rounded(px(radius::CARD));
        ctx.scene.push_layer(Some(b)).quad(card);
        self.opening.set_waker(&ctx.waker);
        let (style, strip) = (SplitterStyle::from_palette(ctx.palette), px(24.0));
        // Docked: the places on the left, the screen in the rest.
        let b = if self.docked {
            let inner = Rect::new(
                (b.min_x() + px(8.0), b.min_y() + px(8.0)),
                (b.size.width - px(8.0), b.size.height - px(16.0)),
            );
            let (side, rest) =
                self.dividers.0[3].split(inner, px(12.0), (style.clone(), ctx.scale));
            self.paint_places(
                &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
                side,
            );
            Rect::new(
                (rest.min_x() - px(8.0), b.min_y()),
                (rest.size.width + px(8.0), b.size.height),
            )
        } else {
            self.dividers.0[3].hide();
            b
        };
        let layer = ctx.scene.push_layer(Some(b));
        let width = b.size.width - px(32.0);
        let x0 = b.min_x() + px(16.0);
        let top = b.min_y() + px(12.0);
        let page = Page { x0, width, small: ds.ui_font(-1.0) };
        self.paint_header(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            &page,
            top,
        );
        let body_top = top + px(40.0);
        let bottom = b.max_y() - px(12.0);
        let area = Rect::new((x0, body_top), (width, (bottom - body_top).max(0.0)));
        let [lists, sections, footer, _] = &mut self.dividers.0;
        // Short: the message in a column beside the rest (the files and changes keep the
        // height); else under them, its share dragged.
        let (upper, message) = if area.size.height < px(COMPACT_H) {
            let column = px(MESSAGE_COLUMN).min(area.size.width * 0.4).round();
            let gap = px(space::LG);
            let upper = Rect::new(
                (area.min_x(), area.min_y()),
                (area.size.width - column - gap, area.size.height),
            );
            let message =
                Rect::new((upper.max_x() + gap, area.min_y()), (column, area.size.height));
            // No divider between them (it stays where the tall layout had it otherwise).
            footer.hide();
            (upper, message)
        } else {
            footer.split(area, strip, (style.clone(), ctx.scale))
        };
        let (files, changes) = lists.split(upper, strip, (style.clone(), ctx.scale));
        let (staged, unstaged) = sections.split(files, strip, (style, ctx.scale));
        for (card, on) in [(staged, true), (unstaged, false)] {
            self.paint_section(
                &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
                (card, on),
            );
        }
        self.paint_diff(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            changes,
        );
        self.paint_message(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            message,
        );
        for divider in &self.dividers.0 {
            divider.paint(ctx.scene);
        }
        self.with_controls(|c, parts| c.settle(parts));
        self.reveal = false;
    }
}
