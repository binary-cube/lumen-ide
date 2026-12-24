//! The effects' gallery: its thumbnails drawn live, a preset chosen, the gallery closed.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The room inside the gallery's card, on its left and right (points).
const CARD_PAD: f32 = 20.0;
/// The gallery (logical pixels): above its list; its head (its title's line, the room kept
/// for the close button, its text's first line's top and a line, the close button from the
/// right and down, its height with one line); a preset's card and a kind's; between sections,
/// a section's title and the room it takes.
const LIST_TOP: f32 = 14.0;
const HEAD_TITLE_H: f32 = 26.0;
const HEAD_CLOSE_ROOM: f32 = 40.0;
const HEAD_TEXT_TOP: f32 = 42.0;
const HEAD_LINE_H: f32 = 18.0;
const HEAD_CLOSE_RIGHT: f32 = 9.0;
const HEAD_CLOSE_DOWN: f32 = 28.0;
const HEAD_H: f32 = 70.0;
const PRESET_W: f32 = 150.0;
const PRESET_H: f32 = 104.0;
const KIND_W: f32 = 170.0;
const KIND_H: f32 = 134.0;
const SECTION_GAP: f32 = 22.0;
const SECTION_TITLE_H: f32 = 18.0;
const SECTION_TITLE_ROOM: f32 = 26.0;

impl Studio {
    /// The gallery of effects (and presets), over the panel: open while choosing.
    pub(crate) fn paint_gallery(&mut self, pen: &mut ScenePen<'_, '_>, draft: &ThemeDraft) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        if !self.gallery_open {
            return;
        }
        let px = |v: f32| ds.px(v);
        let area = self.list;
        let inset = px(space::LG);
        let r = Rect::new(
            (area.min_x() + inset, area.min_y() + px(space::SM)),
            (area.size.width - 2.0 * inset, area.size.height - px(space::LG)),
        );
        if r.size.width <= 0.0 || r.size.height <= 0.0 {
            return;
        }
        let layer = scene.push_layer(Some(self.bounds));
        // The panel under it is covered to its edges: nothing of it shows around the card.
        layer.quad(Quad::filled(area, ds.palette.editor_background));
        ds::surface((&mut *layer, ds), r, (ds::Elevation::High, radius::XL));
        let head = self.paint_gallery_head(&mut Pen { layer, text, icons, ds }, r);
        let body = Rect::new(
            (r.min_x(), r.min_y() + head),
            (r.size.width, (r.size.height - head - px(space::SM)).max(0.0)),
        );
        ds::Divider::across(
            (r.min_x() + ds.line(), r.max_x() - ds.line()),
            body.min_y() - px(space::XS),
        )
        .paint((layer, ds));
        // The scrolled body: the presets, then the kinds by place.
        let layer = scene.push_layer(Some(body));
        let pad = px(CARD_PAD);
        let col = Column { ds: *ds, x0: body.min_x() + pad, w: body.size.width - 2.0 * pad };
        let top = body.min_y() + px(LIST_TOP) - self.gallery_scroll.round();
        let mut found = GalleryCards::default();
        let cards_pen = &mut Pen { layer, text, icons, ds };
        let y = self.paint_presets(cards_pen, (&col, top), (draft, &mut found));
        let y = self.paint_kinds(cards_pen, (&col, y), &mut found);
        self.gallery_h = y - top;
        if self.gallery_to_end && self.gallery_h > 0.0 {
            self.gallery_to_end = false;
            self.gallery_scroll = (self.gallery_h - self.list.size.height * 0.6).max(0.0);
        }
        self.paint_thumbs(scene, (icons, ds), (draft, body, found));
    }

    /// The gallery's header in its card `r`: the title, its line under it (on two lines when
    /// narrow: the header grows to fit), ×. Its height.
    fn paint_gallery_head(&mut self, pen: &mut Pen<'_, '_>, r: Rect) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let pad = px(CARD_PAD);
        let title_font = ds.ui_font(type_scale::HEADING_LG).with_weight(Font::SEMIBOLD);
        let title = pen.text.shape_line(&t("studio.gallery_title"), &title_font);
        let base = ds::optical_baseline(r.min_y() + px(space::LG), px(HEAD_TITLE_H), &title_font);
        draw_text(pen.layer, (&title, (r.min_x() + pad, base), p.text));
        let small = ds.ui_font(type_scale::LABEL);
        let lines = ds::wrap(
            pen.text,
            (&t("studio.gallery_detail"), &small),
            (r.size.width - 2.0 * pad - px(HEAD_CLOSE_ROOM), 2),
        );
        for (i, line) in lines.iter().enumerate() {
            let sub = pen.text.shape_line(line, &small);
            let top = r.min_y() + px(HEAD_TEXT_TOP + HEAD_LINE_H * i as f32);
            let base = ds::optical_baseline(top, px(HEAD_LINE_H), &small);
            draw_text(pen.layer, (&sub, (r.min_x() + pad, base), p.text_muted));
        }
        let close = ds::clear_button(
            (&mut *pen.layer, pen.icons, ds),
            (r.max_x() - pad - px(HEAD_CLOSE_RIGHT), r.min_y() + px(HEAD_CLOSE_DOWN)),
            self.hover == Some(Hit::Gallery(false)),
        );
        self.hits.push((close, Hit::Gallery(false)));
        px(HEAD_H + HEAD_LINE_H * (lines.len().max(1) - 1) as f32)
    }

    /// The presets' cards from `y`, the one in use chosen. Where they end.
    fn paint_presets(
        &self,
        pen: &mut Pen<'_, '_>,
        (col, y): (&Column<'_>, f32),
        (draft, found): (&ThemeDraft, &mut GalleryCards),
    ) -> f32 {
        let px = |v: f32| pen.ds.px(v);
        let y = gallery_section(pen, (col, y), &t("studio.gallery_presets"));
        let grid =
            form::Grid::new(((col.x0, y), col.w), (px(PRESET_W), px(PRESET_H), px(space::MD)));
        let current = Row::Preset.current(draft);
        let dark = rows::dark(draft);
        for (n, id) in presets::ALL.iter().enumerate() {
            let cell = grid.cell(n);
            let hit = Hit::Choice(Row::Preset, n + 1);
            let name = t(&format!("decorations.preset_{}", id.replace('-', "_")));
            let thumb = form::gallery_card(
                &mut pen.lend(),
                form::GalleryCardSpec {
                    rect: cell,
                    thumb_h: 64.0,
                    title: &name,
                    detail: None,
                    badge: None,
                    selected: current == n + 1,
                    hovered: self.hover == Some(hit.clone()),
                },
            );
            found.thumbs.push(GalleryThumb {
                rect: thumb,
                key: format!("preset:{id}"),
                layers: presets::layers(id, dark).unwrap_or_default(),
            });
            found.cards.push((cell, hit));
        }
        y + grid.height(presets::ALL.len()) + px(SECTION_GAP)
    }

    /// The effects' kinds by place, from `y`: each its card with what it does and what it
    /// costs. Where they end.
    fn paint_kinds(
        &self,
        pen: &mut Pen<'_, '_>,
        (col, mut y): (&Column<'_>, f32),
        found: &mut GalleryCards,
    ) -> f32 {
        let px = |v: f32| pen.ds.px(v);
        for place in Place::ALL {
            let kinds: Vec<(usize, LayerKind)> = LayerKind::ALL
                .iter()
                .copied()
                .enumerate()
                .filter(|(_, k)| Place::of(*k) == place)
                .collect();
            if kinds.is_empty() {
                continue;
            }
            y = gallery_section(pen, (col, y), &place.label());
            let grid =
                form::Grid::new(((col.x0, y), col.w), (px(KIND_W), px(KIND_H), px(space::MD)));
            for (n, (k, kind)) in kinds.iter().enumerate() {
                let cell = grid.cell(n);
                let hit = Hit::Choice(Row::Add, *k);
                let spec = LayerSpec::new(*kind);
                let detail = t(&format!("studio.kind_{}_detail", kind.id().replace('-', "_")));
                let cost = cost_label(spec.cost());
                let tone =
                    if spec.cost() == Cost::Light { ds::Tone::Neutral } else { ds::Tone::Warning };
                let thumb = form::gallery_card(
                    &mut pen.lend(),
                    form::GalleryCardSpec {
                        rect: cell,
                        thumb_h: 72.0,
                        title: &rows::kind_label(*kind),
                        detail: Some(&detail),
                        badge: Some((&cost, tone)),
                        selected: false,
                        hovered: self.hover == Some(hit.clone()),
                    },
                );
                let key = format!("kind:{}", kind.id());
                found.thumbs.push(GalleryThumb { rect: thumb, key, layers: vec![spec] });
                found.cards.push((cell, hit));
            }
            y += grid.height(kinds.len()) + px(SECTION_GAP);
        }
        y
    }

    /// The thumbnails: their background (the theme's), the effect drawn in it — moving only
    /// under the mouse; then the cards answer where they show in `body`.
    fn paint_thumbs(
        &mut self,
        scene: &mut render_api::Scene,
        (icons, ds): (&icons::Icons, &Ctx<'_>),
        (draft, body, found): (&ThemeDraft, Rect, GalleryCards),
    ) {
        let GalleryCards { thumbs, cards } = found;
        let dark = rows::dark(draft);
        let base_color = draft_color(draft, "base");
        let hovered_key = cards
            .iter()
            .zip(&thumbs)
            .find(|((_, hit), _)| self.hover.as_ref() == Some(hit))
            .map(|(_, thumb)| thumb.key.clone());
        self.gallery_moving = hovered_key.is_some();
        let time = self.anim_time();
        for thumb in &thumbs {
            let at = scene_layer_for(scene, thumb.rect, body);
            at.quad(Quad::filled(thumb.rect, base_color).rounded(ds.px(radius::SM)));
            let moving = hovered_key.as_deref() == Some(thumb.key.as_str());
            let time = if moving { time } else { STATIC_TIME };
            self.paint_thumb_effect((at, icons), (thumb, dark), (ds.scale, time));
        }
        for (cell, hit) in cards {
            if let Some(cell) = cell.intersect(&body) {
                self.hits.push((cell, hit));
            }
        }
    }

    /// A thumbnail's effect, from a painter kept while the gallery is open.
    pub(super) fn paint_thumb_effect(
        &mut self,
        (layer, icons): (&mut Layer, &icons::Icons),
        (thumb, dark): (&GalleryThumb, bool),
        (scale, time): (f32, f32),
    ) {
        let Some(provider) = self.decorations.clone() else { return };
        let key = thumb.key.as_str();
        if !self.gallery_painters.iter().any(|(k, _)| k == key) {
            let decorations = Arc::new(Decorations { layers: thumb.layers.clone(), dark });
            let Some(painter) = provider.preview(&decorations) else { return };
            self.gallery_painters.push((key.to_owned(), painter));
        }
        let Some((_, painter)) = self.gallery_painters.iter_mut().find(|(k, _)| k == key) else {
            return;
        };
        let frame = DecorationFrame {
            geometry: Geometry {
                window: thumb.rect,
                scale,
                top_inset: 0.0,
                top_bar: 0.0,
                keep_clear: &[],
            },
            covered: &[],
            editor: &[],
            time,
            icons: Some(icons),
        };
        painter.paint(&frame, layer);
    }

    /// The gallery closed, its thumbnails' painters let go.
    pub(crate) fn close_gallery(&mut self) {
        self.gallery_open = false;
        self.gallery_painters.clear();
        self.gallery_moving = false;
    }

    /// The draft's decorations started from preset `id` (`none`: none); `false` if there's
    /// no such preset.
    pub(crate) fn use_preset(&mut self, id: &str) -> bool {
        if self.draft().is_none() {
            return false;
        }
        let at = match id {
            "none" => 0,
            _ => match presets::ALL.iter().position(|p| *p == id) {
                Some(i) => i + 1,
                None => return false,
            },
        };
        self.change(move |draft, _| Row::Preset.choose(draft, at));
        self.open_layers.clear();
        self.sections.clear();
        self.preview();
        true
    }
}

/// What the gallery's cards leave to draw and to answer: their thumbnails, their places.
#[derive(Default)]
struct GalleryCards {
    thumbs: Vec<GalleryThumb>,
    cards: Vec<(Rect, Hit)>,
}

/// A section's title in the gallery at `y`, in capitals. Where its cards start.
fn gallery_section(pen: &mut Pen<'_, '_>, (col, y): (&Column<'_>, f32), title: &str) -> f32 {
    let ds = pen.ds;
    let font = ds.ui_font(type_scale::COUNT).with_weight(Font::SEMIBOLD);
    let shaped = pen.text.shape_line(&title.to_uppercase(), &font);
    let base = ds::optical_baseline(y, ds.px(SECTION_TITLE_H), &font);
    draw_text(pen.layer, (&shaped, (col.x0, base), ds.palette.text_muted));
    y + ds.px(SECTION_TITLE_ROOM)
}
