//! Drawing the manager: the list on the left, the chosen template's form in the middle, its
//! preview on the right (when there's room), laid out from the model's state.

use code_intelligence::Places;
use kernel::Rect;
use render_api::Quad;
use ui_components::button_row::Item;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Pen, ScenePen, SegmentedSpec, Tone};
use ui_components::template_preview::{self, Shown};
use ui_components::{MultilineSpec, ViewerPaint};

use ui_components::list_view::ListSource;

use super::*;
use crate::application::editing::{Problem, Saving};

/// The saving status's band: its height, and its text's room inside it when tinted (points).
const STATUS_H: f32 = 24.0;
const STATUS_INSET: f32 = 8.0;

/// The room around and between parts (logical pixels).
const PAD: f32 = 16.0;
const GAP: f32 = 10.0;
/// The list's width at first, and the least a separator leaves it (logical pixels).
pub(super) const LIST_W: f32 = 300.0;
const LIST_MIN: f32 = 200.0;
/// The share of the tab the list takes at most: the form keeps the rest.
const LIST_MOST_SHARE: f32 = 0.5;
/// The list's share of a tab too narrow for its least width and the form's.
const LIST_NARROW_SHARE: f32 = 0.4;
/// The preview's share of what's beside the list, before the user drags its separator.
const PREVIEW_SHARE: f32 = 0.4;
/// The separators' strip, taken by the mouse (logical pixels).
const EDGE_STRIP: f32 = 8.0;
/// A field's height, a label's above it (logical pixels).
const FIELD_H: f32 = 30.0;
const LABEL_H: f32 = 20.0;
/// The bar over the body (logical pixels).
const BAR_H: f32 = 32.0;
/// The preview's width bounds, and the room the form keeps before it shows (logical pixels).
const PREVIEW_MIN: f32 = 260.0;
const PREVIEW_MAX: f32 = 460.0;
const FORM_MIN: f32 = 420.0;
/// The places' field's width, at most (logical pixels).
const PLACES_W: f32 = 220.0;
/// The most lines the preview shows.
const PREVIEW_LINES: usize = 80;

/// The body's bar: what it writes, its icon and tooltip key, its group.
const INSERTS: [(Insert, &str, &str, u8); 5] = [
    (Insert::Place, "text-cursor", "code_templates.insert_place", 0),
    (Insert::PlaceAround, "braces", "code_templates.insert_place_around", 0),
    (Insert::Choice, "list", "code_templates.insert_choice", 0),
    (Insert::End, "arrow-right-to-line", "code_templates.insert_end", 0),
    (Insert::Variable, "tag", "code_templates.insert_variable", 1),
];

/// The bar's buttons.
pub(super) fn inserts() -> Vec<Item<Insert>> {
    INSERTS
        .iter()
        .map(|(id, icon, tip, group)| Item { id: *id, icon, tip: i18n::t(tip), group: *group })
        .collect()
}

/// The room between the list's card and its rows' left (logical pixels).
const ROWS_SIDE: f32 = 6.0;

/// The scrollbar's lane on the rows' right (logical pixels): beside them, never over them.
pub(super) const BAR_LANE: f32 = 12.0;

/// The room under the last row, so it doesn't touch the card's edge (logical pixels).
const ROWS_BOTTOM: f32 = 6.0;

/// The room right of the scrollbar's lane, so the bar keeps clear of the separator beside the
/// list (logical pixels).
pub(super) const BAR_END: f32 = 12.0;

impl ManagerView {
    /// Draws the view (its [`ui_components::Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.store.set_waker(&ctx.waker);
        self.take_changes();
        let ViewerPaint { bounds: b, scale, text, scene, palette, icons, focused, .. } = ctx;
        let ds = Ctx::new(palette, scale);
        scene.push_layer(Some(b)).quad(Quad::filled(b, palette.editor_background));
        self.hits.clear();
        let mut pen = ScenePen { scene, text, icons, ds: &ds };
        self.laid = (b, scale);
        let (list_w, preview_w) = self.columns(b, &ds);
        let list = Rect::new((b.min_x(), b.min_y()), (list_w, b.size.height));
        self.paint_list(&mut pen, (list, focused));
        // An import's question in the form's and the preview's place.
        if let Some(incoming) = self.asking() {
            let rest = Rect::new((list.max_x(), b.min_y()), (b.size.width - list_w, b.size.height));
            self.exchanging.area = rest;
            self.paint_question(&mut pen, (rest, &incoming));
            self.edges[0].set_style(SplitterStyle::from_palette(palette));
            self.edges[0].set_bounds(
                Rect::new(
                    ((list.max_x() - ds.px(EDGE_STRIP) / 2.0).round(), b.min_y()),
                    (ds.px(EDGE_STRIP), b.size.height),
                ),
                scale,
            );
            self.edges[1].set_bounds(Rect::default(), scale);
            self.edges[0].paint(pen.scene);
            return;
        }
        self.exchanging.area = Rect::default();
        let form = Rect::new(
            (list.max_x(), b.min_y()),
            (b.size.width - list_w - preview_w, b.size.height),
        );
        self.paint_form(&mut pen, (form, focused));
        let style = SplitterStyle::from_palette(palette);
        let strip = ds.px(EDGE_STRIP);
        let edge =
            |x: f32| Rect::new(((x - strip / 2.0).round(), b.min_y()), (strip, b.size.height));
        self.edges[0].set_style(style.clone());
        self.edges[0].set_bounds(edge(list.max_x()), scale);
        if preview_w > 0.0 {
            let area = Rect::new((form.max_x(), b.min_y()), (preview_w, b.size.height));
            self.paint_preview(&mut pen, area);
            self.edges[1].set_style(style);
            self.edges[1].set_bounds(edge(form.max_x()), scale);
        } else {
            self.edges[1].set_bounds(Rect::default(), scale);
        }
        // After the columns: their handles reach over them.
        for splitter in &self.edges {
            splitter.paint(pen.scene);
        }
        if self.places.is_open() {
            self.places.paint(&mut pen, (self.places_field, b), "");
        }
        if self.languages.is_open() {
            self.languages.paint(&mut pen, (self.languages_field, b), "");
        }
    }

    /// The list's and the preview's widths in `b` (physical pixels): what the separators gave,
    /// kept within what leaves the form its room; no preview when there's no room for it.
    pub(super) fn columns(&self, b: Rect, ds: &Ctx<'_>) -> (f32, f32) {
        let (list, preview) = self.widths;
        // The list at most a share of the tab and what leaves the form its room; in a tab too
        // narrow for both, a share of it (never wider than the tab).
        let most = (b.size.width * LIST_MOST_SHARE).min(b.size.width - ds.px(FORM_MIN));
        let list_w = match most >= ds.px(LIST_MIN) {
            true => ds.px(list).clamp(ds.px(LIST_MIN), most),
            false => b.size.width * LIST_NARROW_SHARE,
        };
        let list_w = list_w.max(0.0).round();
        let rest = b.size.width - list_w;
        let most = rest - ds.px(FORM_MIN);
        if most < ds.px(PREVIEW_MIN) {
            return (list_w, 0.0);
        }
        let preview_w = match preview {
            Some(w) => ds.px(w).clamp(ds.px(PREVIEW_MIN), most),
            None => (rest * PREVIEW_SHARE).clamp(ds.px(PREVIEW_MIN), ds.px(PREVIEW_MAX).min(most)),
        };
        (list_w, preview_w.round())
    }

    /// A separator dragged: its line's place turned into its column's width (logical pixels).
    pub(super) fn edges_moved(&mut self) {
        let (b, scale) = self.laid;
        let scale = scale.max(f32::EPSILON);
        if let Some(x) = self.edges_to[0].take() {
            self.widths.0 = ((x - b.min_x()) / scale).max(LIST_MIN);
        }
        if let Some(x) = self.edges_to[1].take() {
            self.widths.1 = Some(((b.max_x() - x) / scale).max(PREVIEW_MIN));
        }
    }

    /// The search, "+" and the list.
    fn paint_list(&mut self, pen: &mut ScenePen<'_, '_>, (area, focused): (Rect, bool)) {
        let ds = pen.ds;
        let pad = ds.px(PAD);
        let size = ds::button_size::ROOMY;
        let top = area.min_y() + pad;
        let plus = ds::square_button(
            ds,
            (area.max_x() - pad - ds.px(size), top + ds.px(size) / 2.0),
            size,
        );
        let import = ds::square_button(
            ds,
            (plus.min_x() - ds.px(GAP / 4.0) - ds.px(size), top + ds.px(size) / 2.0),
            size,
        );
        let field = Rect::new(
            (area.min_x() + pad, top),
            (import.min_x() - ds.px(GAP / 2.0) - area.min_x() - pad, ds.px(size)),
        );
        {
            let mut layer = pen.layer(Some(area));
            let typing = focused && self.controls.focused() == Some(SEARCH);
            self.search.paint(&mut layer, (field, typing), &i18n::t("code_templates.search"));
            for (r, icon) in [(plus, "plus"), (import, "download")] {
                let hovered = self.hovered.is_some_and(|p| r.contains(p));
                ds::button(
                    &mut layer,
                    r,
                    ButtonSpec::new(ButtonKind::Ghost).icon(icon).hovered(hovered),
                );
            }
        }
        self.hits.push((plus, Hit::New));
        self.hits.push((import, Hit::Import));
        // The rows from the field down, room left under the last one and on their right for
        // the scrollbar's lane (it never covers them).
        let rows = Rect::new(
            (area.min_x() + ds.px(ROWS_SIDE), field.max_y() + ds.px(GAP)),
            (
                area.size.width - ds.px(ROWS_SIDE + BAR_LANE + BAR_END),
                (area.max_y() - field.max_y() - ds.px(GAP) - ds.px(ROWS_BOTTOM)).max(0.0),
            ),
        );
        if self.store.model().reading() && self.rows.is_empty() {
            let reading = i18n::t("code_templates.reading");
            ds::loader(
                &mut pen.layer(Some(area)),
                (rows.min_x() + pad, rows.min_y() + pad),
                &ds::Loader::with_text(&reading),
            );
            return;
        }
        if self.rows.is_empty() {
            let title = i18n::t("code_templates.nothing_found");
            ds::empty_state(&mut pen.layer(Some(area)), rows, (&title, None));
            return;
        }
        self.rows.find_icons((pen.icons, pen.ds.palette));
        // The rows' keys as the view has them: the chosen row in the accent then, else grey.
        let keyed = focused && matches!(self.controls.focused(), Some(ROWS) | None);
        self.list.list_mut().cursor_mut().follow_focus(keyed);
        self.list.paint(pen, (rows, &self.rows));
    }

    /// The chosen template's form: its fields, where it applies and is kept, what keeps it
    /// from being saved, its body under the bar.
    fn paint_form(&mut self, pen: &mut ScenePen<'_, '_>, (area, focused): (Rect, bool)) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let Some(draft) = self.draft().cloned() else {
            let (title, detail) =
                (i18n::t("code_templates.none"), i18n::t("code_templates.none_detail"));
            ds::empty_state(&mut pen.layer(Some(area)), area, (&title, Some(&detail)));
            return;
        };
        let editable = draft.editable();
        let (x, width) = (area.min_x() + px(PAD), area.size.width - 2.0 * px(PAD));
        let mut y = area.min_y() + px(PAD);
        let focus = self.controls.focused().filter(|_| focused);
        let style = ds::field_style(ds, ds.ui_font(type_scale::BODY), false);
        let invalid = ds::field_style(ds, ds.ui_font(type_scale::BODY), true);
        let taken = matches!(draft.problem, Some(Problem::Taken(_)));
        // The abbreviations and the languages, side by side; the description under them.
        let half = ((width - px(GAP)) / 2.0).floor();
        {
            let icons = pen.icons;
            let Pen { layer, text, .. } = &mut pen.layer(Some(area));
            let (layer, text) = (&mut **layer, &mut **text);
            label((layer, text, ds), (x, y), &i18n::t("code_templates.abbreviations"));
            let right = x + half + px(GAP);
            label((layer, text, ds), (right, y), &i18n::t("code_templates.languages"));
            y += px(LABEL_H);
            let at = Rect::new((x, y), (half, px(FIELD_H)));
            let shown = if taken { &invalid } else { &style };
            let hint = i18n::t("code_templates.abbreviations_hint");
            let focused = focus == Some(ABBREVIATIONS);
            self.abbreviations.paint((layer, text), (at, focused), (&hint, shown));
            let at = Rect::new((right, y), (width - half - px(GAP), px(FIELD_H)));
            self.paint_languages(&mut Pen { layer, text, ds, icons }, (&draft, at));
            y += px(FIELD_H + GAP);
            label((layer, text, ds), (x, y), &i18n::t("code_templates.description"));
            y += px(LABEL_H);
            let at = Rect::new((x, y), (width, px(FIELD_H)));
            let hint = i18n::t("code_templates.description_hint");
            let focused = focus == Some(DESCRIPTION);
            self.description.paint((layer, text), (at, focused), (&hint, &style));
            y += px(FIELD_H + GAP);
        }
        // Where it applies, where it's kept (a built-in one: read only, duplicated to change).
        y = self.paint_places(pen, (&draft, x, width), y);
        // What keeps it from being saved, or where its saving is.
        y = self.paint_status(pen, (&draft, x, width), y);
        // The bar and the body.
        let mid = y + px(BAR_H) / 2.0;
        {
            let mut layer = pen.layer(Some(area));
            if editable {
                self.bar.paint(
                    &mut layer,
                    (x - px(space::XS), mid, x + width),
                    (&self.bar_items, &|_| false),
                );
            }
        }
        y += px(BAR_H);
        let body = Rect::new((x, y), (width, (area.max_y() - px(PAD) - y).max(px(FIELD_H * 2.0))));
        self.remark();
        let hint = i18n::t("code_templates.body_hint");
        let spec = MultilineSpec::new(&hint).focused(focus == Some(BODY)).marks(&self.marks.1);
        self.body.paint(pen, body, spec);
    }

    /// The languages' field: those named, or "Any language" (its list opened by a click).
    fn paint_languages(&mut self, pen: &mut Pen<'_, '_>, (draft, field): (&Draft, Rect)) {
        let named = draft.data.languages.join(", ");
        let any = i18n::t("code_templates.any_language");
        let hovered = self.hovered.is_some_and(|p| field.contains(p));
        let spec = ds::DropdownSpec {
            value: &named,
            open: self.languages.is_open(),
            hovered,
            enabled: draft.editable(),
            note: None,
            placeholder: Some(&any),
        };
        ds::dropdown(pen, field, spec);
        self.languages_field = field;
        if draft.editable() {
            self.hits.push((field, Hit::Languages));
        }
    }

    /// The segmented choices of where it applies and where it's kept.
    fn paint_places(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (draft, x, width): (&Draft, f32, f32),
        y: f32,
    ) -> f32 {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let mut layer = pen.layer(None);
        label((layer.layer, layer.text, ds), (x, y), &i18n::t("code_templates.applies"));
        let mid = y + px(LABEL_H) + px(FIELD_H) / 2.0;
        let hovered = self.hovered;
        let under = move |r: Rect| hovered.is_some_and(|p| r.contains(p));
        let choices = self.place_choices(&draft.data);
        let value = choices.iter().find(|(id, _)| *id == draft.data.context).map(|(_, n)| n);
        let w = px(PLACES_W).min(width / 2.0);
        let field = Rect::new((x, mid - px(FIELD_H) / 2.0), (w, px(FIELD_H)));
        let enabled = draft.editable() && choices.len() > 1;
        let spec = ds::DropdownSpec {
            value: value.map_or("", String::as_str),
            open: self.places.is_open(),
            hovered: under(field),
            enabled,
            note: None,
            placeholder: None,
        };
        ds::dropdown(&mut layer, field, spec);
        self.places_field = field;
        if enabled {
            self.hits.push((field, Hit::Applies));
        }
        let kept_x = x + w + px(PAD * 2.0);
        label((layer.layer, layer.text, ds), (kept_x, y), &i18n::t("code_templates.kept"));
        if !draft.editable() {
            let duplicate = i18n::t("code_templates.duplicate_to_change");
            let spec = ButtonSpec::new(ButtonKind::Secondary).icon("copy").label(&duplicate);
            let bw = ds::button_width((layer.text, ds), &spec, px(ds::button_size::ROOMY));
            let r = Rect::new(
                (kept_x, mid - px(ds::button_size::ROOMY) / 2.0),
                (bw.min(x + width - kept_x), px(ds::button_size::ROOMY)),
            );
            ds::button(&mut layer, r, spec.hovered(under(r)));
            self.hits.push((r, Hit::Duplicate));
        } else {
            let scopes: Vec<Scope> = [Scope::Project, Scope::Global]
                .into_iter()
                .filter(|s| *s != Scope::Project || self.project)
                .collect();
            let names: Vec<String> = scopes.iter().map(|s| super::list::place_name(*s)).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let w = ds::segmented_width(layer.text, ds, &names);
            let chosen = scopes.iter().position(|s| *s == draft.scope).unwrap_or(0);
            let spec = SegmentedSpec::new(kept_x + w, mid, &names).selected(chosen);
            for (r, scope) in ds::segmented(&mut layer, spec).into_iter().zip(scopes) {
                self.hits.push((r, Hit::Kept(scope)));
            }
        }
        y + px(LABEL_H + FIELD_H + GAP)
    }

    /// A line under the places: what keeps the draft from being saved (in the danger color),
    /// a built-in one's note, or where its saving is.
    fn paint_status(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (draft, x, width): (&Draft, f32, f32),
        y: f32,
    ) -> f32 {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let (said, tone) = match (&draft.problem, self.store.model().saving.get()) {
            (_, _) if !draft.editable() => (i18n::t("code_templates.read_only"), None),
            (Some(Problem::Taken(abbreviation)), _) => (
                i18n::tr!("code_templates.taken", abbreviation = abbreviation.as_str()),
                Some(Tone::Danger),
            ),
            (Some(Problem::Template(problem)), _) => (problem_text(problem), Some(Tone::Danger)),
            (None, Saving::Failed(why)) => (
                i18n::tr!("code_templates.not_saved", why = failure_text(why).as_str()),
                Some(Tone::Danger),
            ),
            (None, Saving::Waiting | Saving::Writing) => (i18n::t("code_templates.saving"), None),
            (None, Saving::Saved) => (i18n::t("code_templates.saved"), None),
        };
        let band_pen = pen.layer(None);
        let h = px(STATUS_H);
        let band = Rect::new((x, y), (width, h));
        if let Some(tone) = tone {
            ds::tone_band((band_pen.layer, ds), band, (tone, 4.0));
        }
        let color = match tone {
            Some(tone) => tone.color(ds.palette),
            None => ds.palette.text_muted,
        };
        let font = ds.ui_font(type_scale::SECONDARY);
        let baseline = ds::optical_baseline(y, h, &font);
        let inset = if tone.is_some() { px(STATUS_INSET) } else { 0.0 };
        ds::draw_ellipsized(
            (band_pen.layer, band_pen.text),
            (&said, &font, color),
            ((x + inset, baseline), width - 2.0 * inset),
        );
        y + h + px(GAP / 2.0)
    }

    /// How it would be put: an example page's values, its places outlined and numbered.
    fn paint_preview(&mut self, pen: &mut ScenePen<'_, '_>, area: Rect) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let x = area.min_x() + px(PAD);
        let mut y = area.min_y() + px(PAD);
        let width = area.size.width - 2.0 * px(PAD);
        {
            let mut layer = pen.layer(Some(area));
            y += ds::section_title_in(
                &mut layer,
                (x, y, width),
                (
                    &i18n::t("code_templates.preview"),
                    Some(&i18n::t("code_templates.preview_detail")),
                ),
            );
        }
        y += px(GAP);
        let Some((example, places, extension)) = self.previewed() else { return };
        let card = Rect::new((x, y), (width, (area.max_y() - px(PAD) - y).max(0.0)));
        let layer = pen.layer(Some(card));
        layer.layer.quad(
            Quad::filled(card, ds.palette.input_background)
                .rounded(px(ds::radius::MD))
                .bordered(ds.line(), ds.palette.input_border),
        );
        let inside = Rect::new(
            (card.min_x() + px(GAP), card.min_y() + px(GAP)),
            (card.size.width - 2.0 * px(GAP), card.size.height - 2.0 * px(GAP)),
        );
        let shown = Shown {
            text: &example,
            places: &places,
            extension: &extension,
            most_lines: PREVIEW_LINES,
            numbered: true,
        };
        template_preview::paint(
            layer.layer,
            layer.text,
            ((ds.palette, ds.scale, 1.0), &shown, inside),
        );
    }

    /// The draft's example (its text, its places) and its language, made again only when its
    /// body or language changed; `None`: no draft, or a body that can't be read.
    fn previewed(&mut self) -> Option<(String, Places, String)> {
        let draft = self.draft()?;
        let language = draft.data.languages.first().cloned().unwrap_or_default();
        let key = (draft.data.body.clone(), language.clone());
        if self.preview.as_ref().is_none_or(|(made, _)| *made != key) {
            let made = snippet_syntax::parse(&draft.data.body).ok().map(|body| {
                let contributed = self.state.variables();
                let rendered = crate::variables::sample(&body, (&language, "    "), &contributed);
                let places = Places::of(&rendered);
                (rendered.text, places)
            });
            self.preview = Some((key, made));
        }
        let (_, made) = self.preview.as_ref()?;
        let (text, places) = made.clone()?;
        Some((text, places, language))
    }

    /// The body's places and variables found again when its text changed.
    fn remark(&mut self) {
        if self.marks.0 == self.body.text() {
            return;
        }
        let text = self.body.text().to_owned();
        let found = snippet_syntax::spans(&text).into_iter().map(|s| s.range).collect();
        self.marks = (text, found);
    }

    /// What a click at `p` acts on (beside the parts).
    pub(super) fn hits_at(&self, p: kernel::Point) -> Option<Hit> {
        self.hits.iter().find(|(r, _)| r.contains(p)).map(|(_, hit)| *hit)
    }
}

/// A field's label, small and muted, at `(x, y)`.
fn label(
    (layer, text, ds): (&mut render_api::Layer, &mut text_layout::TextSystem, &Ctx<'_>),
    (x, y): (f32, f32),
    said: &str,
) {
    let font = ds.ui_font(type_scale::SECONDARY);
    let baseline = ds::optical_baseline(y, ds.px(LABEL_H) - ds.px(space::XS), &font);
    let color = ds.palette.text_muted;
    ds::draw_ellipsized((layer, text), (said, &font, color), ((x, baseline), f32::INFINITY));
}

/// A template's problem, as the user reads it.
fn problem_text(problem: &code_intelligence::templates::TemplateProblem) -> String {
    use code_intelligence::templates::TemplateProblem as P;
    match problem {
        P::NoAbbreviation => i18n::t("code_templates.problem_no_abbreviation"),
        P::BadAbbreviation(name) => {
            i18n::tr!("code_templates.problem_abbreviation", name = name.as_str())
        }
        P::TooManyNames => i18n::t("code_templates.problem_names"),
        P::Body(error) => {
            i18n::tr!("code_templates.problem_body", at = (error.at + 1).to_string().as_str())
        }
    }
}
