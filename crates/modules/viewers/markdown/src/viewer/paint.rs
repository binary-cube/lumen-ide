//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

impl MarkdownViewer {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.bounds = ctx.bounds;
        let palette = ctx.palette;
        let width = ctx.bounds.size.width;
        self.waker.clone_from(&ctx.waker);
        self.drawn.set_waker(ctx.waker.clone());
        self.drawn.poll();
        self.take_built();
        let news = self.layout_model.model().news.stamp();
        self.tell_layout(crate::application::layout_build::LayoutMessage::Poll(ctx.waker.clone()));
        if self.layout_model.model().news.stamp() != news {
            self.dirty = true;
        }
        let wrap = settings::wrap_code();
        let stale = self.dirty
            || self.layout.as_ref().is_none_or(|l| {
                l.version != self.version
                    || l.width != width
                    || l.scale != ctx.scale
                    || l.wrap != wrap
                    || self.shows_lost_image(l, ctx.bounds)
            })
            || self.built_with.as_ref() != Some(palette);
        // Made only when something is to be built (the palette is copied into it).
        if stale && self.layout_model.model().building.is_none() {
            let version = self.version;
            let want =
                build::Want { version, width, scale: ctx.scale, wrap, palette: palette.clone() };
            if self.layout_model.model().failed.as_ref() != Some(&want) {
                self.build(want, ctx.text);
            }
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
        self.edge_scroll();
        let copy = self.copy_button();
        let selected = self.selected();
        let Some(layout) = &self.layout else {
            self.with_controls(|c, parts| c.settle(parts));
            return;
        };
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, palette.editor_background));
        // Whole pixels, so text and boxes scroll in step (no jitter).
        let dy = b.min_y() - self.scroll.round();
        let visible = |r: &Rect| r.max_y() + dy >= b.min_y() && r.min_y() + dy <= b.max_y();
        let offset = |r: &Rect| {
            Rect::new((r.min_x() + b.min_x(), r.min_y() + dy), (r.size.width, r.size.height))
        };
        // The selection, under everything it covers (a formula's glyphs, a diagram's shapes,
        // the text; what's tinted over it lets it show).
        let boxes = selected.map_or_else(Vec::new, |(from, to)| {
            select::boxes(&layout.runs, (from, to), |r| visible(r))
        });
        for (rect, _, _) in boxes.iter().filter(|(_, scroll, _)| scroll.is_none()) {
            layer.quad(Quad::filled(offset(rect), palette.selection));
        }
        for item in &layout.items {
            match item {
                Item::Rect { rect, color, radius } if visible(rect) => {
                    layer.quad(Quad::filled(offset(rect), *color).rounded(*radius));
                }
                Item::Border { rect, color, width, radius } if visible(rect) => {
                    layer.quad(
                        Quad::filled(offset(rect), kernel::Rgba::TRANSPARENT)
                            .rounded(*radius)
                            .bordered(*width, *color),
                    );
                }
                Item::Image { rect, image } if visible(rect) => {
                    layer.image(image, offset(rect));
                    budget::drawn(image);
                }
                Item::Picture { rect, path, stamp, decode } => {
                    // Decoded a screen ahead; drawn when it's in view.
                    let margin = b.size.height;
                    let near = Rect::new(
                        (rect.min_x(), rect.min_y() - margin),
                        (rect.size.width, rect.size.height + 2.0 * margin),
                    );
                    if visible(&near)
                        && let Some(image) =
                            self.drawn.images.image((path, *stamp), (*decode, ctx.scale))
                        && visible(rect)
                    {
                        layer.image(&image, offset(rect));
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
                    if visible(&near) {
                        let at = offset(rect);
                        let placement = tiles::Placement {
                            origin: Point::new(at.min_x(), at.min_y()),
                            stretch: 1.0,
                            view: b,
                            margin,
                            fetch: true,
                        };
                        tiles::draw(layer, (&mut self.drawn.tiles, *key), (scene, *k, placement));
                    }
                }
                _ => {}
            }
        }
        for item in &layout.items {
            match item {
                Item::Text { x, baseline, text, font, color } => {
                    let y = baseline + dy;
                    if y + font.size < b.min_y() || y - font.size > b.max_y() {
                        continue;
                    }
                    let shaped = ctx.text.shape_line(text, font);
                    draw_text(layer, (&shaped, ((x + b.min_x()).round(), y.round()), *color));
                }
                Item::Icon { rect, name, color } if visible(rect) => {
                    if let Some(id) = ctx.icons.id(name) {
                        draw_icon((layer, ctx.icons), (id, offset(rect), *color));
                    }
                }
                _ => {}
            }
        }
        // Code blocks that scroll across: their text clipped to their frame, moved by its
        // own scroll.
        for item in &layout.items {
            let Item::Scroll { view, block, content, room, items } = item else { continue };
            if !visible(view) {
                continue;
            }
            let clip = offset(view);
            let shift = self
                .code_scroll
                .get(block)
                .copied()
                .unwrap_or(0.0)
                .clamp(0.0, (content - room).max(0.0))
                .round();
            let inner = ctx.scene.push_layer(Some(clip.intersect(&b).unwrap_or(clip)));
            for (rect, _, _) in boxes.iter().filter(|(_, scroll, _)| *scroll == Some(*block)) {
                let r = offset(rect);
                let r = Rect::new((r.min_x() - shift, r.min_y()), (r.size.width, r.size.height));
                inner.quad(Quad::filled(r, palette.selection));
            }
            for it in items {
                let Item::Text { x, baseline, text, font, color } = it else { continue };
                let y = baseline + dy;
                if y + font.size < b.min_y() || y - font.size > b.max_y() {
                    continue;
                }
                let shaped = ctx.text.shape_line(text, font);
                draw_text(inner, (&shaped, ((x - shift + b.min_x()).round(), y.round()), *color));
            }
        }
        // The hovered block's bar across (or the one being dragged).
        if let Some((block, view, metrics)) = self.hscroll_block() {
            let v = offset(&view);
            // The whole track: the thumb widened on hover fits it (a thinner one cut its
            // rounded ends); at rest it sits by the edge as before.
            let thickness = ui_components::Scrollbar::track_thickness(ctx.scale);
            let track = Rect::new((v.min_x(), v.max_y() - thickness), (v.size.width, thickness));
            let bar = self.hbar.get_or_insert_with(|| {
                ui_components::Scrollbar::new(
                    ui_components::ScrollbarStyle::from_palette(palette),
                    ui_components::Orientation::Horizontal,
                )
            });
            bar.set_style(ui_components::ScrollbarStyle::from_palette(palette));
            bar.set_track(track, ctx.scale);
            bar.set_expansion(if bar.is_hovered() || bar.is_dragging() { 1.0 } else { 0.0 });
            bar.paint(ctx.scene, metrics);
            self.hbar_block = Some(block);
        } else if !self.hbar.as_ref().is_some_and(ui_components::Scrollbar::is_dragging) {
            self.hbar_block = None;
        }
        let layer = ctx.scene.push_layer(Some(b));
        // What sits over scrolled text (a code block's language).
        for item in &layout.items {
            let Item::Badge { pill, bg, text } = item else { continue };
            if !visible(pill) {
                continue;
            }
            layer.quad(Quad::filled(offset(pill), *bg).rounded((4.0 * ctx.scale).round()));
            if let Item::Text { x, baseline, text, font, color } = &**text {
                let shaped = ctx.text.shape_line(text, font);
                draw_text(
                    layer,
                    (&shaped, ((x + b.min_x()).round(), (baseline + dy).round()), *color),
                );
            }
        }
        // The hovered code block's copy button, over its language; a diagram's "open
        // larger".
        let buttons = copy
            .map(|(_, b)| (b, "copy"))
            .into_iter()
            .chain(self.zoom_button().map(|(_, b)| (b, "maximize-2")));
        let ds = ds::Ctx::new(palette, ctx.scale);
        for (button, icon) in buttons {
            let over = self.hover.is_some_and(|h| button.contains(h));
            let spec = ds::ButtonSpec::new(ds::ButtonKind::Raised)
                .icon(icon)
                .icon_size(FLOATING_ICON)
                .rest_tone(ds::Tone::Neutral)
                .hovered(over);
            ds::button(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                offset(&button),
                spec,
            );
        }
        // Over the previews' budget: what's been out of sight longest goes.
        budget::frame_done(budget::GPU_BUDGET);
        // The scrollbar (only when the document is taller than the view).
        let (height, scroll) = (layout.height, self.scroll);
        self.vbar.paint(ctx.scene, (palette, ctx.scale), (b, height, scroll));
        // What the bars want of the frames, for the questions that come before the next one.
        self.with_controls(|c, parts| c.settle(parts));
    }
}
