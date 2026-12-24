//! `DiagramView` drawn: its parts painted on the scene.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::type_scale;

impl DiagramView {
    /// The page drawn for the palette (made again when the document, the page or the theme
    /// changed).
    pub(super) fn drawing(&mut self, palette: &ui_components::Palette) -> Option<Arc<Drawing>> {
        let diagram = self.diagram.as_ref()?;
        let page = diagram.doc.pages.get(self.page)?;
        let theme = theme_of(palette);
        let colors = [theme.canvas, theme.fill, theme.stroke, theme.text].map(Rgba::to_rgba8);
        let key = (diagram.version, self.page, colors);
        if let Some((drawing, made_for)) = &self.drawing
            && *made_for == key
        {
            return Some(Arc::clone(drawing));
        }
        let drawing = Arc::new(draw(page, &theme));
        // What's chosen and gone (deleted, undone) let go.
        if !self.selection.is_empty() {
            let there: std::collections::HashSet<&str> = drawing
                .boxes
                .iter()
                .map(|(b, _)| b.as_str())
                .chain(drawing.ways.iter().map(|(w, _)| w.as_str()))
                .collect();
            self.selection.retain(|id| there.contains(id.as_str()));
        }
        // A new generation: its tiles made as it's drawn, the last whole set shown meanwhile;
        // after an edit (the same page, the same colors), only the tiles it touches.
        if let Some((before, (_, page, colors))) = &self.drawing
            && (*page, *colors) == (key.1, key.2)
        {
            self.tiles.carry((before, self.generation), (&drawing, self.generation + 1));
        }
        self.generation += 1;
        self.drawing = Some((Arc::clone(&drawing), key));
        Some(drawing)
    }

    pub(super) fn paint_message(&self, ctx: &mut ViewerPaint<'_>, message: &str) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let font = ds.ui_font(type_scale::BODY);
        let layer = ctx.scene.push_layer(Some(self.bounds));
        let shaped = ctx.text.shape_line(message, &font);
        let x = (self.bounds.center().x - shaped.width / 2.0).round();
        let y = (self.bounds.center().y + font.size / 2.0).round();
        draw_text(layer, (&shaped, (x, y), ctx.palette.text_muted));
    }

    /// The grid, its lines `grid` diagram units apart (none when they'd be too close).
    pub(super) fn paint_grid(
        &self,
        layer: &mut render_api::Layer,
        (sheet, grid): (Rect, f32),
        color: Rgba,
    ) {
        let k = self.camera.k(self.scale);
        let mut step = grid * k;
        if step <= 0.0 {
            return;
        }
        // Too dense: every few lines.
        while step < 8.0 * self.scale {
            step *= 4.0;
        }
        let origin = self.camera.to_screen(Point::new(0.0, 0.0), sheet, self.scale);
        let line = self.scale.max(1.0);
        let mut x = sheet.min_x() + (origin.x - sheet.min_x()).rem_euclid(step);
        while x < sheet.max_x() {
            layer.quad(Quad::filled(
                Rect::new((x.round(), sheet.min_y()), (line, sheet.size.height)),
                color,
            ));
            x += step;
        }
        let mut y = sheet.min_y() + (origin.y - sheet.min_y()).rem_euclid(step);
        while y < sheet.max_y() {
            layer.quad(Quad::filled(
                Rect::new((sheet.min_x(), y.round()), (sheet.size.width, line)),
                color,
            ));
            y += step;
        }
    }

    /// A text drawn at its place (its lines wrapped to its box when it wraps).
    pub(super) fn paint_text(
        &mut self,
        (font, index): (u64, usize),
        (layer, text): (&mut render_api::Layer, &mut TextSystem),
        ((sheet, family), t): ((Rect, &text_layout::FontFamily), &Text),
    ) {
        let k = self.camera.k(self.scale);
        let corner = self.camera.to_screen(t.area.origin, sheet, self.scale);
        let area = Rect::new((corner.x, corner.y), (t.area.size.width * k, t.area.size.height * k));
        // Out of view: not laid out. How far past its box a text can reach: at most its
        // characters side by side (an em and a bit each), its words one under another —
        // never more than it was allowed before.
        let size = t.size * k;
        let (across, down) = ((t.reach.0 * size).min(2000.0), (t.reach.1 * size).min(500.0));
        if area.max_x() + across < sheet.min_x()
            || area.min_x() - across > sheet.max_x()
            || area.max_y() + down < sheet.min_y()
            || area.min_y() - down > sheet.max_y()
        {
            return;
        }
        // Laid out once per drawing and zoom step (a pan moves it; a zoom lays it out again
        // only when it crosses a step), the last few steps kept.
        let key = (self.generation, font);
        if self.laid.0 != key {
            self.laid = (key, Vec::new());
        }
        let (step, kq) = crate::texts::text_step(k);
        let steps = &mut self.laid.1;
        match steps.iter().position(|(s, _)| *s == step) {
            // The latest first.
            Some(at) => steps[..=at].rotate_right(1),
            None => {
                steps.insert(0, (step, Vec::new()));
                steps.truncate(LAID_STEPS);
            }
        }
        let cache = &mut steps[0].1;
        if cache.len() <= index {
            cache.resize_with(index + 1, || None);
        }
        let laid = cache[index].get_or_insert_with(|| {
            let at_step = Rect::new((0.0, 0.0), (t.area.size.width * kq, t.area.size.height * kq));
            Arc::new(crate::texts::lay((text, family), (t, at_step), kq))
        });
        let (lines, line_h) = &**laid;
        crate::texts::draw(layer, (lines, (*line_h, t)), (area.origin, (kq, k / kq)));
    }

    /// The pages' tabs: pills along the bottom bar (the one shown in force), a line over
    /// them.
    pub(super) fn paint_tabs(&mut self, ctx: &mut ViewerPaint<'_>, area: Rect) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let layer = ctx.scene.push_layer(Some(area));
        layer.quad(Quad::filled(area, p.tab_bar_background));
        ds::Divider::across((area.min_x(), area.max_x()), area.min_y()).paint((layer, &ds));
        let mid = area.min_y() + area.size.height / 2.0;
        let mut x = area.min_x() + ds.px(TABS_INSET);
        self.tabs.clear();
        for (i, name) in self.page_names().iter().enumerate() {
            if x > area.max_x() {
                break;
            }
            let tab = PillTab::new(name).on(i == self.page, false);
            let drawn = tab_strip::pill_tab(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (x, mid),
                &tab,
            );
            self.tabs.push((drawn.pill, i));
            x = drawn.pill.max_x() + ds.px(tab_strip::TAB_GAP);
        }
    }
}

impl DiagramView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        self.waker.set(ctx.waker.as_ref());
        self.tiles.set_waker(ctx.waker.as_ref());
        self.bounds = ctx.bounds;
        self.scale = ctx.scale;
        let canvas = ctx.palette.editor_background;
        ctx.scene
            .push_layer(Some(ctx.bounds))
            .quad(Quad::filled(ctx.bounds, canvas).rounded(ds::radius::CARD * ctx.scale));
        if let Some(why) = self.error.clone().filter(|_| self.diagram.is_none()) {
            self.paint_message(&mut ctx, &tr!("diagram_editor.unreadable", reason = why));
            return;
        }
        let Some(drawing) = self.drawing(ctx.palette) else {
            let message = if self.file.model().loading {
                t("diagram_editor.loading")
            } else {
                t("diagram_editor.empty")
            };
            self.paint_message(&mut ctx, &message);
            return;
        };
        let sheet = self.sheet();
        if !self.fitted && sheet.size.width > 0.0 {
            self.camera.fit(drawing.bounds, sheet, self.scale);
            self.fitted = true;
        }
        self.paint_drawing(&mut ctx, (&drawing, sheet));
        let layer = ctx.scene.push_layer(Some(sheet));
        self.paint_editing(layer, ctx.palette);
        self.paint_connections((layer, ctx.text), ctx.palette, ctx.icons);
        self.paint_quick(&mut ScenePen {
            scene: ctx.scene,
            text: ctx.text,
            icons: ctx.icons,
            ds: &Ctx::new(ctx.palette, ctx.scale),
        });
        if self.editing.is_some() {
            let ds = Ctx::new(ctx.palette, ctx.scale);
            self.paint_text_field(&mut ScenePen {
                scene: ctx.scene,
                text: ctx.text,
                icons: ctx.icons,
                ds: &ds,
            });
        }
        let tabs = Rect::new(
            (sheet.min_x(), sheet.max_y()),
            (sheet.size.width, self.bounds.max_y() - sheet.max_y()),
        );
        self.paint_tabs(&mut ctx, tabs);
        let theme = theme_of(ctx.palette);
        if self.show_palette {
            self.paint_palette(&mut ctx, &theme);
        }
        self.paint_properties(&mut ctx);
        self.paint_toolbar(&mut ctx);
    }

    /// The page in `sheet`: its background and grid, the drawing's tiles (only those in
    /// view), then its texts over the shapes and lines (a layer of their own: its images are
    /// drawn before its quads, an edge's label's patch included).
    fn paint_drawing(
        &mut self,
        ctx: &mut ViewerPaint<'_>,
        (drawing, sheet): (&Arc<Drawing>, Rect),
    ) {
        let page = self.diagram.as_ref().and_then(|d| d.doc.pages.get(self.page));
        let (grid, background) = page.map_or((None, None), |p| {
            (p.grid().then(|| p.grid_size() as f32), p.background().and_then(crate::look::color))
        });
        let layer = ctx.scene.push_layer(Some(sheet));
        if let Some(bg) = background {
            layer.quad(Quad::filled(sheet, bg));
        }
        if let Some(grid) = grid {
            self.paint_grid(layer, (sheet, grid), ctx.palette.indent_guide);
        }
        let corner = self.camera.to_screen(drawing.bounds.origin, sheet, self.scale);
        let at = Place { corner, k: self.camera.k(self.scale), view: sheet };
        let (masks, whole) = self.tiles.visible(drawing, self.generation, at);
        self.whole = whole;
        for (tile, stretch, corner) in masks {
            for (image, r) in tile.iter() {
                let place = Rect::new(
                    (corner.x + r.min_x() * stretch, corner.y + r.min_y() * stretch),
                    (r.size.width * stretch, r.size.height * stretch),
                );
                layer.image(image, place);
            }
        }
        let family = ctx.palette.ui_font.clone();
        let layer = ctx.scene.push_layer(Some(sheet));
        // The font's identity, once a paint (the texts' layouts are kept per font).
        let font = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            family.hash(&mut h);
            h.finish()
        };
        for (i, text) in drawing.texts.iter().enumerate() {
            self.paint_text((font, i), (layer, ctx.text), ((sheet, &family), text));
        }
    }
}
