//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The commit view (logical pixels): the strip of its splitters, its room on both sides
/// together, its body below its top, the docked part's gap.
const STRIP_H: f32 = 24.0;
const MARGINS: f32 = 32.0;
const BODY_TOP: f32 = 40.0;
const DOCK_GAP: f32 = 12.0;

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
        let (style, strip) = (SplitterStyle::from_palette(ctx.palette), px(STRIP_H));
        // Docked: the places on the left, the screen in the rest.
        let pen = &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds };
        let b = self.docked_bounds(pen, (b, style.clone()));
        let layer = ctx.scene.push_layer(Some(b));
        let width = b.size.width - px(MARGINS);
        let x0 = b.min_x() + px(space::LG);
        let top = b.min_y() + px(space::MD);
        let page = Page { x0, width, small: ds.ui_font(type_scale::SECONDARY) };
        self.paint_header(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            &page,
            top,
        );
        let body_top = top + px(BODY_TOP);
        let bottom = b.max_y() - px(space::MD);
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
        self.reveal = false;
    }

    /// Docked, the places in a column on the left and the rest of `b` for the screen;
    /// otherwise `b` whole (the places' divider hidden).
    fn docked_bounds(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (b, style): (Rect, SplitterStyle),
    ) -> Rect {
        let px = |v: f32| pen.ds.px(v);
        if self.docked {
            let inner = Rect::new(
                (b.min_x() + px(space::SM), b.min_y() + px(space::SM)),
                (b.size.width - px(space::SM), b.size.height - px(space::LG)),
            );
            let (side, rest) = self.dividers.0[3].split(inner, px(DOCK_GAP), (style, pen.ds.scale));
            self.paint_places(pen, side);
            Rect::new(
                (rest.min_x() - px(space::SM), b.min_y()),
                (rest.size.width + px(space::SM), b.size.height),
            )
        } else {
            self.dividers.0[3].hide();
            b
        }
    }
}
