//! Drawing the view: what it shows, laid out from its state.

use super::*;
use render_api::{Layer, Scene};
use text_layout::TextSystem;
use ui_components::Palette;
use ui_components::ds::Pen;

impl MarkdownViewer {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.bounds = ctx.bounds;
        let palette = ctx.palette;
        self.waker.clone_from(&ctx.waker);
        self.drawn.set_waker(ctx.waker.clone());
        self.drawn.poll();
        self.take_built();
        self.sync_layout((ctx.text, palette), (ctx.bounds, ctx.scale), ctx.waker.clone());
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
        self.edge_scroll();
        let copy = self.copy_button();
        let selected = self.selected();
        let Some(layout) = &self.layout else {
            return;
        };
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, palette.editor_background));
        // Whole pixels, so text and boxes scroll in step (no jitter).
        let frame = Frame { b, dy: b.min_y() - self.scroll.round() };
        // The selection, under everything it covers (a formula's glyphs, a diagram's shapes,
        // the text; what's tinted over it lets it show).
        let boxes = selected.map_or_else(Vec::new, |(from, to)| {
            select::boxes(&layout.runs, (from, to), |r| frame.visible(r))
        });
        for (rect, _, _) in boxes.iter().filter(|(_, scroll, _)| scroll.is_none()) {
            layer.quad(Quad::filled(frame.offset(rect), palette.selection));
        }
        paint_shapes((layer, &mut self.drawn), &layout.items, (frame, ctx.scale));
        let ds = ds::Ctx::new(palette, ctx.scale);
        paint_texts(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            &layout.items,
            frame,
        );
        let code = (&layout.items[..], &self.code_scroll, &boxes[..]);
        paint_scrolled_code((ctx.scene, ctx.text), code, (frame, palette));
        self.paint_code_bar(ctx.scene, frame, (palette, ctx.scale));
        let Some(layout) = &self.layout else { return };
        let layer = ctx.scene.push_layer(Some(b));
        paint_badges((layer, ctx.text), &layout.items, (frame, ctx.scale));
        let pen = &mut Pen {
            layer,
            text: ctx.text,
            icons: ctx.icons,
            ds: &ds::Ctx::new(palette, ctx.scale),
        };
        self.paint_floating_buttons(pen, copy, frame);
        // Over the previews' budget: what's been out of sight longest goes.
        budget::frame_done(budget::GPU_BUDGET);
        // The scrollbar (only when the document is taller than the view).
        let height = self.layout.as_ref().map_or(0.0, |l| l.height);
        let scroll = self.scroll;
        self.vbar.paint(ctx.scene, (palette, ctx.scale), (b, height, scroll));
    }

    /// The layout followed: its build's news taken, built again when what it was made for
    /// changed (the text, the width, the scale, the wrap, the palette, a picture lost) and
    /// none is being built (the same want that failed not asked again).
    fn sync_layout(
        &mut self,
        (text, palette): (&mut TextSystem, &Palette),
        (bounds, scale): (Rect, f32),
        waker: Option<Arc<dyn Fn() + Send + Sync>>,
    ) {
        let width = bounds.size.width;
        let ctx_bounds = bounds;
        let news = self.layout_model.model().news.stamp();
        self.tell_layout(crate::application::layout_build::LayoutMessage::Poll(waker));
        if self.layout_model.model().news.stamp() != news {
            self.dirty = true;
        }
        let wrap = settings::wrap_code();
        let stale = self.dirty
            || self.layout.as_ref().is_none_or(|l| {
                l.version != self.version
                    || l.width != width
                    || l.scale != scale
                    || l.wrap != wrap
                    || self.shows_lost_image(l, ctx_bounds)
            })
            || self.built_with.as_ref() != Some(palette);
        // Made only when something is to be built (the palette is copied into it).
        if stale && self.layout_model.model().building.is_none() {
            let version = self.version;
            let want = build::Want { version, width, scale, wrap, palette: palette.clone() };
            if self.layout_model.model().failed.as_ref() != Some(&want) {
                self.build(want, text);
            }
        }
    }

    /// The hovered code block's bar across (or the one being dragged): the whole track, so
    /// the thumb widened on hover fits it (a thinner one cut its rounded ends); at rest it
    /// sits by the edge as before.
    fn paint_code_bar(
        &mut self,
        scene: &mut Scene,
        frame: Frame,
        (palette, scale): (&Palette, f32),
    ) {
        if let Some((block, view, metrics)) = self.hscroll_block() {
            let v = frame.offset(&view);
            let thickness = ui_components::Scrollbar::track_thickness(scale);
            let track = Rect::new((v.min_x(), v.max_y() - thickness), (v.size.width, thickness));
            let bar = self.hbar.get_or_insert_with(|| {
                ui_components::Scrollbar::new(
                    ui_components::ScrollbarStyle::from_palette(palette),
                    ui_components::Orientation::Horizontal,
                )
            });
            bar.set_style(ui_components::ScrollbarStyle::from_palette(palette));
            bar.set_track(track, scale);
            bar.set_expansion(if bar.is_hovered() || bar.is_dragging() { 1.0 } else { 0.0 });
            bar.paint(scene, metrics);
            self.hbar_block = Some(block);
        } else if !self.hbar.as_ref().is_some_and(ui_components::Scrollbar::is_dragging) {
            self.hbar_block = None;
        }
    }

    /// The hovered code block's copy button, over its language; a diagram's "open larger".
    fn paint_floating_buttons(
        &self,
        pen: &mut Pen<'_, '_>,
        copy: Option<(usize, Rect)>,
        frame: Frame,
    ) {
        let buttons = copy
            .map(|(_, b)| (b, "copy"))
            .into_iter()
            .chain(self.zoom_button().map(|(_, b)| (b, "maximize-2")));
        for (button, icon) in buttons {
            let over = self.hover.is_some_and(|h| button.contains(h));
            let spec = ds::ButtonSpec::new(ds::ButtonKind::Raised)
                .icon(icon)
                .icon_size(FLOATING_ICON)
                .rest_tone(ds::Tone::Neutral)
                .hovered(over);
            ds::button(pen, frame.offset(&button), spec);
        }
    }
}

/// Where the document is drawn: the view's bounds and how far it's scrolled (whole pixels).
#[derive(Clone, Copy)]
struct Frame {
    b: Rect,
    dy: f32,
}

impl Frame {
    /// Whether `r` (in the document) is in view.
    fn visible(&self, r: &Rect) -> bool {
        r.max_y() + self.dy >= self.b.min_y() && r.min_y() + self.dy <= self.b.max_y()
    }

    /// `r` (in the document) where it's drawn.
    fn offset(&self, r: &Rect) -> Rect {
        Rect::new((r.min_x() + self.b.min_x(), r.min_y() + self.dy), (r.size.width, r.size.height))
    }
}

/// The shapes under the text: rectangles, borders, images, pictures (decoded a screen ahead;
/// drawn when in view), diagrams (their tiles in view, those a screen away made ahead).
fn paint_shapes(
    (layer, drawn): (&mut Layer, &mut layout::Drawn),
    items: &[Item],
    (frame, scale): (Frame, f32),
) {
    let b = frame.b;
    for item in items {
        match item {
            Item::Rect { rect, color, radius } if frame.visible(rect) => {
                layer.quad(Quad::filled(frame.offset(rect), *color).rounded(*radius));
            }
            Item::Border { rect, color, width, radius } if frame.visible(rect) => {
                layer.quad(
                    Quad::filled(frame.offset(rect), kernel::Rgba::TRANSPARENT)
                        .rounded(*radius)
                        .bordered(*width, *color),
                );
            }
            Item::Image { rect, image } if frame.visible(rect) => {
                layer.image(image, frame.offset(rect));
                budget::drawn(image);
            }
            Item::Picture { rect, path, stamp, decode } => {
                // Decoded a screen ahead; drawn when it's in view.
                let margin = b.size.height;
                let near = Rect::new(
                    (rect.min_x(), rect.min_y() - margin),
                    (rect.size.width, rect.size.height + 2.0 * margin),
                );
                if frame.visible(&near)
                    && let Some(image) = drawn.images.image((path, *stamp), (*decode, scale))
                    && frame.visible(rect)
                {
                    layer.image(&image, frame.offset(rect));
                    budget::drawn(&image);
                }
            }
            Item::Diagram { rect, scene, k, key } => {
                // The tiles in view, and those a screen away made ahead.
                let margin = b.size.height;
                let near = Rect::new(
                    (rect.min_x(), rect.min_y() - margin),
                    (rect.size.width, rect.size.height + 2.0 * margin),
                );
                if frame.visible(&near) {
                    let at = frame.offset(rect);
                    let placement = tiles::Placement {
                        origin: Point::new(at.min_x(), at.min_y()),
                        stretch: 1.0,
                        view: b,
                        margin,
                        fetch: true,
                    };
                    tiles::draw(layer, (&mut drawn.tiles, *key), (scene, *k, placement));
                }
            }
            _ => {}
        }
    }
}

/// The texts and the icons in view.
fn paint_texts(pen: &mut Pen<'_, '_>, items: &[Item], frame: Frame) {
    let (b, dy) = (frame.b, frame.dy);
    let (layer, typeset, icons) = (&mut *pen.layer, &mut *pen.text, pen.icons);
    for item in items {
        match item {
            Item::Text { x, baseline, text, font, color } => {
                let y = baseline + dy;
                if y + font.size < b.min_y() || y - font.size > b.max_y() {
                    continue;
                }
                let shaped = typeset.shape_line(text, font);
                draw_text(layer, (&shaped, ((x + b.min_x()).round(), y.round()), *color));
            }
            Item::Icon { rect, name, color } if frame.visible(rect) => {
                if let Some(id) = icons.id(name) {
                    draw_icon((layer, icons), (id, frame.offset(rect), *color));
                }
            }
            _ => {}
        }
    }
}

/// The items, each code block's scroll, the selection's boxes (with the block they scroll
/// with).
type ScrolledCode<'a> =
    (&'a [Item], &'a std::collections::HashMap<usize, f32>, &'a [(Rect, Option<usize>, bool)]);

/// Code blocks that scroll across: their text (and the selection on it) clipped to their
/// frame, moved by its own scroll.
fn paint_scrolled_code(
    (scene, typeset): (&mut Scene, &mut TextSystem),
    (items, code_scroll, boxes): ScrolledCode<'_>,
    (frame, palette): (Frame, &Palette),
) {
    let (b, dy) = (frame.b, frame.dy);
    for item in items {
        let Item::Scroll { view, block, content, room, items } = item else { continue };
        if !frame.visible(view) {
            continue;
        }
        let clip = frame.offset(view);
        let shift = code_scroll
            .get(block)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, (content - room).max(0.0))
            .round();
        let inner = scene.push_layer(Some(clip.intersect(&b).unwrap_or(clip)));
        for (rect, _, _) in boxes.iter().filter(|(_, scroll, _)| *scroll == Some(*block)) {
            let r = frame.offset(rect);
            let r = Rect::new((r.min_x() - shift, r.min_y()), (r.size.width, r.size.height));
            inner.quad(Quad::filled(r, palette.selection));
        }
        for it in items {
            let Item::Text { x, baseline, text, font, color } = it else { continue };
            let y = baseline + dy;
            if y + font.size < b.min_y() || y - font.size > b.max_y() {
                continue;
            }
            let shaped = typeset.shape_line(text, font);
            draw_text(inner, (&shaped, ((x - shift + b.min_x()).round(), y.round()), *color));
        }
    }
}

/// What sits over scrolled text (a code block's language).
fn paint_badges(
    (layer, typeset): (&mut Layer, &mut TextSystem),
    items: &[Item],
    (frame, scale): (Frame, f32),
) {
    let (b, dy) = (frame.b, frame.dy);
    // What sits over scrolled text (a code block's language).
    for item in items {
        let Item::Badge { pill, bg, text } = item else { continue };
        if !frame.visible(pill) {
            continue;
        }
        layer.quad(Quad::filled(frame.offset(pill), *bg).rounded((4.0 * scale).round()));
        if let Item::Text { x, baseline, text, font, color } = &**text {
            let shaped = typeset.shape_line(text, font);
            draw_text(layer, (&shaped, ((x + b.min_x()).round(), (baseline + dy).round()), *color));
        }
    }
}
