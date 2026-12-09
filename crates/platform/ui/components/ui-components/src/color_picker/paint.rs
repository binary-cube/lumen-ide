//! `ColorPicker` drawn: its parts painted on the scene.

use super::*;
use crate::Painter;
use crate::ds::Pen;

impl ColorPicker {
    pub fn paint(&mut self, painter: Painter<'_>) {
        let Painter { text, scene, palette, icons } = painter;
        self.parts.clear();
        if !self.open {
            return;
        }
        // Its own frames while it appears, whoever holds it.
        if self.moving() {
            scene.want_frame(kernel::time::now(), "color-picker");
        }
        let t = self.appear.value();
        let ctx = Ctx::new(palette, self.scale).with_opacity(t);
        let px = |v: f32| ctx.px(v);
        let (w, h) = (px(284.0), px(356.0));
        let v = self.viewport;
        // Below the color's line (which stays visible), aligned with the swatch; above if it
        // doesn't fit below.
        let place = ds::PopoverPlace {
            side: ds::PopoverSide::Below,
            right: false,
            gap: px(ds::POPOVER_GAP),
            margin: px(8.0),
            bottom: px(8.0),
        };
        let (at, under) = ds::popover_rect(self.anchor, (w, h), (v, place));
        // It comes toward its anchor as it appears.
        let lift = (1.0 - t) * px(6.0);
        let y = if under { at.min_y() + lift } else { at.min_y() - lift };
        let card = Rect::new((at.min_x().round(), y.round()), (w, h));
        self.card = card;
        let layer = scene.push_layer(None);
        ds::surface((layer, &ctx), card, (Elevation::Medium, radius::LG));

        let pad = px(14.0);
        let geo = Card { rect: card, pad, inner_w: w - 2.0 * pad, opacity: t };
        let y = self.paint_square(&geo, scene, &ctx);
        let (overlay, y) = self.paint_bands(y, &geo, (scene, &ctx));
        self.paint_handles(overlay, &ctx);
        let y = self.paint_formats((y, &geo), (text, icons), (overlay, &ctx));
        let field = self.paint_field((y, &geo), (text, icons), (overlay, &ctx));
        self.paint_input(field, (text, scene, &ctx));
        let y = field.max_y() + px(14.0);
        self.paint_buttons((y, &geo), (text, icons), (scene, &ctx));
    }

    /// The saturation / brightness square (texture of the current hue), from the card's
    /// top; returns the y below it.
    pub(super) fn paint_square(&mut self, geo: &Card, scene: &mut Scene, ctx: &Ctx<'_>) -> f32 {
        let card = geo.rect;
        let y = card.min_y() + geo.pad;
        self.sv = Rect::new((card.min_x() + geo.pad, y), (geo.inner_w, ctx.px(150.0)));
        let sv_image = self.sv_texture();
        let images = scene.push_layer(Some(card));
        images.images.push(render_api::ImageInstance::new(sv_image, self.sv, geo.opacity));
        self.sv.max_y() + ctx.px(14.0)
    }

    /// The preview (old | new) and the hue and alpha bands at `y`, with the frames that
    /// round the corners; returns the layer over them and the y below.
    pub(super) fn paint_bands<'s>(
        &mut self,
        y: f32,
        geo: &Card,
        (scene, ctx): (&'s mut Scene, &Ctx<'_>),
    ) -> (&'s mut Layer, f32) {
        let px = |v: f32| ctx.px(v);
        let card = geo.rect;
        let preview = Rect::new((card.min_x() + geo.pad, y), (px(38.0), px(38.0)));
        let bars_x = preview.max_x() + px(12.0);
        let bars_w = card.max_x() - geo.pad - bars_x;
        self.hue = Rect::new((bars_x, y + px(2.0)), (bars_w, px(12.0)));
        self.alpha = Rect::new((bars_x, self.hue.max_y() + px(10.0)), (bars_w, px(12.0)));
        let hue_image = self.hue_texture();
        let alpha_image = self.alpha_texture();
        // The checkerboard under what can be transparent: real squares (a stretched
        // texture smears into stripes on the long band).
        let squares = scene.push_layer(Some(card));
        let cell = (self.alpha.size.height / 2.0).round().max(1.0);
        checkerboard((squares, ctx), self.alpha, cell);
        checkerboard((squares, ctx), preview, cell);
        let bars = scene.push_layer(Some(card));
        for (r, image) in [(self.hue, &hue_image), (self.alpha, &alpha_image)] {
            bars.images.push(render_api::ImageInstance::new(image.clone(), r, geo.opacity));
        }
        let half = Rect::new(
            (preview.min_x(), preview.min_y()),
            (preview.size.width / 2.0, preview.size.height),
        );
        let other = Rect::new(
            (half.max_x(), preview.min_y()),
            (preview.size.width - half.size.width, preview.size.height),
        );
        let overlay = scene.push_layer(Some(card));
        overlay.quad(Quad::filled(half, ctx.fade(self.original)));
        overlay.quad(Quad::filled(other, ctx.fade(self.color())));
        // Rounded corners: a frame in the card color over the edges.
        for (r, rad) in
            [(self.sv, radius::SM), (preview, radius::SM), (self.hue, 6.0), (self.alpha, 6.0)]
        {
            frame((overlay, ctx), r, px(rad));
        }
        (overlay, preview.max_y() + px(14.0))
    }

    /// The handles: on the square and on the hue and alpha bands.
    pub(super) fn paint_handles(&self, overlay: &mut Layer, ctx: &Ctx<'_>) {
        let px = |v: f32| ctx.px(v);
        let color = self.color();
        let opaque = color.with_alpha(1.0);
        let sv_handle = Point::new(
            self.sv.min_x() + self.hsva[1] * self.sv.size.width,
            self.sv.min_y() + (1.0 - self.hsva[2]) * self.sv.size.height,
        );
        handle((overlay, ctx), (sv_handle, px(14.0)), opaque);
        let hue_color = from_hsva([self.hsva[0], 1.0, 1.0, 1.0]);
        let hx = self.hue.min_x() + self.hsva[0] / 360.0 * self.hue.size.width;
        handle(
            (overlay, ctx),
            (Point::new(hx, self.hue.min_y() + self.hue.size.height / 2.0), px(16.0)),
            hue_color,
        );
        let ax = self.alpha.min_x() + self.hsva[3] * self.alpha.size.width;
        handle(
            (overlay, ctx),
            (Point::new(ax, self.alpha.min_y() + self.alpha.size.height / 2.0), px(16.0)),
            color,
        );
    }

    /// The format at `y`: HEX | RGBA | HSLA; returns the y below it.
    pub(super) fn paint_formats(
        &mut self,
        (y, geo): (f32, &Card),
        (text, icons): (&mut TextSystem, &icons::Icons),
        (overlay, ctx): (&mut Layer, &Ctx<'_>),
    ) -> f32 {
        let px = |v: f32| ctx.px(v);
        let labels = FORMATS.map(|(_, label)| label);
        let spec = ds::SegmentedSpec {
            right: 0.0,
            mid: y + px(FORMATS_H) / 2.0,
            labels: &labels,
            selected: FORMATS
                .iter()
                .position(|(f, _)| Some(*f) == self.format)
                .unwrap_or(usize::MAX),
            hovered: (0..FORMATS.len()).find(|i| self.hover == Some(Part::Format(*i))),
        };
        let look = ds::SegmentedLook {
            height: FORMATS_H,
            place: ds::SegmentPlace::Fill { x: geo.rect.min_x() + geo.pad, width: geo.inner_w },
            ..Default::default()
        };
        let parts = &mut self.parts;
        ds::segmented_styled(
            &mut Pen { layer: overlay, text, icons, ds: ctx },
            (spec, look),
            |i, r| {
                parts.push((r, Part::Format(i)));
            },
        );
        y + px(FORMATS_H) + px(10.0)
    }

    /// The box of the field with the color text at `y` (and the eyedropper to its right);
    /// returns the field.
    pub(super) fn paint_field(
        &mut self,
        (y, geo): (f32, &Card),
        (text, icons): (&mut TextSystem, &icons::Icons),
        (overlay, ctx): (&mut Layer, &Ctx<'_>),
    ) -> Rect {
        let px = |v: f32| ctx.px(v);
        let p = ctx.palette;
        let eyedropper = EYEDROPPER.load(std::sync::atomic::Ordering::Relaxed);
        let dropper_w = if eyedropper { px(40.0) } else { 0.0 };
        let field = Rect::new((geo.rect.min_x() + geo.pad, y), (geo.inner_w - dropper_w, px(32.0)));
        if eyedropper {
            let b = Rect::new(
                (field.max_x() + px(8.0), y),
                (px(ds::button_size::SPACIOUS), px(ds::button_size::SPACIOUS)),
            );
            let spec = ds::ButtonSpec::new(ds::ButtonKind::Soft)
                .icon("pipette")
                .rest_tone(ds::Tone::Neutral)
                .hovered(self.hover == Some(Part::Eyedropper));
            ds::button(&mut Pen { layer: overlay, text, icons, ds: ctx }, b, spec);
            self.parts.push((b, Part::Eyedropper));
        }
        self.input_rect = field;
        let border = if self.input_error {
            p.danger
        } else if self.input_focused {
            p.accent.with_alpha(0.6)
        } else {
            p.card_border
        };
        overlay.quad(
            Quad::filled(field, ctx.fade(p.search_field_background))
                .rounded(px(radius::SM + 1.0))
                .bordered(ctx.line(), ctx.fade(border)),
        );
        field
    }

    /// The color text, on its own layer clipped to the `field`.
    pub(super) fn paint_input(
        &mut self,
        field: Rect,
        (text, scene, ctx): (&mut TextSystem, &mut Scene, &Ctx<'_>),
    ) {
        let p = ctx.palette;
        let style = TextInputStyle {
            font: ctx.code_font(-0.5),
            background: Rgba::TRANSPARENT,
            border: Rgba::TRANSPARENT,
            border_focused: Rgba::TRANSPARENT,
            text: ctx.fade(p.text),
            placeholder: ctx.fade(p.text_muted),
            selection: ctx.fade(p.selection),
            caret: ctx.fade(p.caret),
            radius: 0.0,
            border_width: 0.0,
            padding: ctx.px(10.0),
            caret_width: ctx.px(1.5).max(1.0),
            lead: 0.0,
            trail: 0.0,
        };
        let input_layer = scene.push_layer(Some(field));
        self.input.paint((input_layer, text), (field, self.input_focused), ("#rrggbb", &style));
    }

    /// The buttons at `y`: Cancel / Apply, on the right.
    pub(super) fn paint_buttons(
        &mut self,
        (y, geo): (f32, &Card),
        (text, icons): (&mut TextSystem, &icons::Icons),
        (scene, ctx): (&mut Scene, &Ctx<'_>),
    ) {
        let px = |v: f32| ctx.px(v);
        let layer = scene.push_layer(Some(geo.rect));
        let button_h = px(30.0);
        let button_font = ds::button_font(ctx);
        let apply_label = i18n::t("color.apply");
        let cancel_label = i18n::t("dialog.cancel");
        let apply_w = (text.shape_line(&apply_label, &button_font).width + px(28.0)).max(px(76.0));
        let cancel_w =
            (text.shape_line(&cancel_label, &button_font).width + px(28.0)).max(px(76.0));
        let apply = Rect::new((geo.rect.max_x() - geo.pad - apply_w, y), (apply_w, button_h));
        let cancel = Rect::new((apply.min_x() - px(8.0) - cancel_w, y), (cancel_w, button_h));
        let apply_spec = ds::ButtonSpec::new(ds::ButtonKind::Primary)
            .label(&apply_label)
            .hovered(self.hover == Some(Part::Apply));
        let cancel_spec = ds::ButtonSpec::new(ds::ButtonKind::Secondary)
            .label(&cancel_label)
            .hovered(self.hover == Some(Part::Cancel));
        ds::button(&mut Pen { layer, text, icons, ds: ctx }, apply, apply_spec);
        ds::button(&mut Pen { layer, text, icons, ds: ctx }, cancel, cancel_spec);
        self.parts.push((apply, Part::Apply));
        self.parts.push((cancel, Part::Cancel));
    }
}
