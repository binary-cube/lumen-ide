//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::space;

use crate::views::parts::PAD;

/// The chain (logical pixels, at the chain's zoom): an edge's arrow, its label's corners, a
/// card's inside inset.
const ARROW: f32 = 7.0;
const LABEL_RADIUS: f32 = 4.0;
const CARD_PAD: f32 = 10.0;
/// An edge not running (of the muted color); a card's border: running, pulsing from at least
/// this up by this much; at rest.
const IDLE_EDGE: f32 = 0.7;
const PULSE_LEAST: f32 = 0.35;
const PULSE_SPAN: f32 = 0.65;
const CARD_EDGE: f32 = 0.8;

impl ChainView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, waker, .. } = ctx;
        // Woken by its runs and its layouts: told once.
        if !self.followed
            && let (Some(data), Some(waker)) = (&self.data, &waker)
        {
            data.runs.follow(waker);
            self.layout.set_waker(&Some(Arc::clone(waker)));
            self.followed = true;
        }
        // Ready before the waker was known.
        self.take_built();
        let now = kernel::time::now();
        let opened = *self.opened.get_or_insert(now);
        let ds = Ctx::new(p, scale);
        self.viewport.bounds = b;
        self.viewport.scale = scale;
        if std::mem::take(&mut self.viewport.fit_pending) {
            self.viewport.fit(self.graph.laid.bounds, None, (0.3, 1.4));
        }
        let layer = scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background));
        let area = self.viewport.area();
        diagram::dot_grid(
            (layer, p),
            (area, self.viewport.to_screen(Point::new(0.0, 0.0)), self.viewport.k()),
        );
        let k = self.viewport.k();
        let fonts = CardFonts::new(p, k);
        let t = now.duration_since(opened).as_secs_f32();
        let pen = &mut Pen { layer, text, icons, ds: &ds };
        self.paint_edges(pen, (&fonts, t));
        self.paint_cards(pen, (&fonts, t));
        self.paint_bar(pen, b);
        if self.graph.parsed.requests.is_empty() {
            ds::empty_state(pen, area, (&i18n::t("http.no_requests"), None));
        }
    }

    /// The edges, each its label before its arrow, a dot flowing along those into a request
    /// that runs (`t`: seconds since the view opened).
    fn paint_edges(&self, pen: &mut Pen<'_, '_>, (fonts, t): (&CardFonts, f32)) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let k = self.viewport.k();
        let graph = &self.graph;
        for (_, to, points, label, at) in &graph.laid.edges {
            let screen: Vec<Point> = points.iter().map(|pt| self.viewport.to_screen(*pt)).collect();
            let running = matches!(self.state_of(*to), Some(RunState::Running));
            let color = if running { p.accent } else { p.text_muted.with_alpha(IDLE_EDGE) };
            diagram::edge(
                &mut *pen.layer,
                (&screen, Dir::Right),
                (
                    k,
                    EdgeStyle {
                        color,
                        dashed: false,
                        head: Head::Arrow { hollow: None },
                        width: EdgeStyle::LINE,
                    },
                ),
            );
            if running {
                let dot = along(&screen, (t * 0.9).fract());
                let s = px(ARROW) * self.viewport.zoom.max(0.5);
                pen.layer.quad(
                    Quad::filled(Rect::new((dot.x - s / 2.0, dot.y - s / 2.0), (s, s)), p.accent)
                        .rounded(s / 2.0),
                );
            }
            let at = self.viewport.to_screen(*at);
            let font = fonts.sub.clone();
            let shaped = pen.text.shape_line(label, &font);
            let pad = px(space::XS);
            let h = (font.size * 1.5).round();
            // Ending at its point (right-aligned: just before the arrow).
            let w = shaped.width + pad * 2.0;
            let r = Rect::new((at.x - w, at.y - h / 2.0), (w, h));
            pen.layer.quad(Quad::filled(r, p.editor_background).rounded(px(LABEL_RADIUS)));
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (r.min_x() + pad, ds::optical_baseline(r.min_y(), r.size.height, &font)),
                    p.text_muted,
                ),
            );
        }
    }

    /// The requests' cards: each its frame, a ring in its run's state (pulsing while it
    /// runs), its method and title, its line.
    fn paint_cards(&self, pen: &mut Pen<'_, '_>, (fonts, t): (&CardFonts, f32)) {
        let ds = pen.ds;
        let (p, px, scale) = (ds.palette, |v: f32| ds.px(v), ds.scale);
        let k = self.viewport.k();
        let pulse = 0.5 + 0.5 * (t * 4.0).sin();
        for (i, rect) in self.graph.laid.cards.iter().enumerate() {
            let Some(request) = self.graph.parsed.requests.get(i) else { continue };
            let r = self.viewport.rect_to_screen(*rect);
            let state = self.state_of(i);
            let look = CardLook { focus: false, hovered: self.hover_card == Some(i), muted: false };
            diagram::card_frame((&mut *pen.layer, ds), (r, look), ((k, self.viewport.zoom), scale));
            let (Some(status), Some(card)) = (self.statuses.get(i), self.graph.texts.get(i)) else {
                continue;
            };
            let color = status.color(p);
            // A ring in the state's color (pulsing while it runs).
            let ring = if matches!(state, Some(RunState::Running)) {
                color.with_alpha(PULSE_LEAST + PULSE_SPAN * pulse)
            } else {
                color.with_alpha(CARD_EDGE)
            };
            if state.is_some() {
                let w = (2.0 * scale).round();
                pen.layer.quad(
                    Quad::filled(r, Rgba::TRANSPARENT)
                        .rounded((10.0 * k).round())
                        .bordered(w, ring),
                );
            }
            let header = Header {
                glyph: &card.glyph,
                color: crate::format::method_color(&request.method, p),
                title: &card.title,
                subtitle: &status.words,
                muted: false,
            };
            let header_rect = diagram::card_header(pen.lend(), (fonts, header), (r, k));
            let row = Rect::new(
                (r.min_x() + px(CARD_PAD) * self.viewport.zoom, header_rect.max_y()),
                (r.size.width, diagram::ROW_H * k),
            );
            let shown = ds::ellipsize(
                pen.text,
                (&card.line, &fonts.row),
                r.size.width - px(CARD_PAD * 2.0) * self.viewport.zoom,
            );
            let shaped = pen.text.shape_line(&shown, &fonts.row);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (row.min_x(), ds::optical_baseline(row.min_y(), row.size.height, &fonts.row)),
                    p.text_muted,
                ),
            );
        }
    }

    /// The toolbar: the title, then Play, Stop (while something runs), Fit.
    fn paint_bar(&mut self, pen: &mut Pen<'_, '_>, b: Rect) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let bar = diagram::toolbar((&mut *pen.layer, ds), b, BAR);
        let title = data_title(self.data.as_ref());
        let x = diagram::toolbar_title(&mut pen.lend(), (bar, bar.min_x() + px(PAD)), &title)
            + px(space::LG);
        self.hits.clear();
        let mut x = x;
        let running = self.running();
        let mid = bar.min_y() + bar.size.height / 2.0;
        for (tool, icon, tone) in [
            (Tool::Play, "play", Some(ds::Tone::Success)),
            (Tool::Stop, "square", Some(ds::Tone::Danger)),
            (Tool::Fit, "maximize-2", None),
        ] {
            let r = ds::square_button(ds, (x, mid), button_size::LARGE);
            let mut spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon(icon)
                .enabled(tool != Tool::Stop || running)
                .hovered(self.hover_tool == Some(tool));
            spec.tone = tone;
            ds::button(&mut pen.lend(), r, spec);
            self.hits.push((r, tool));
            x = r.max_x() + px(space::XS);
        }
    }
}
