//! The Effects category: the effects in use, a card each (folded to one line — its handle
//! for the order, its icon, its name, what it's set to in a few words, its switch, its menu:
//! Duplicate, Reset, Remove; opened, its options in sections: Look, Motion, Intensity,
//! Place), "+ Add effect" (a gallery: the presets, then every kind grouped by where it
//! shows — Edges, Background, Corners, Screen — each with a thumbnail moving under the
//! mouse, a line saying what it is and what it costs), "Use these with every theme", and
//! the decorations' own "Performance and accessibility" (animated / still / off, the frame
//! rate, when they stop, the system's reduce motion, the estimated cost).

mod cost;
mod gallery;
mod layer;
use crate::views::panel::{Control, RowAt};
use crate::*;
use model::Global;
use theming::decorations::{
    Cost, Decorations, FieldKind, FieldValue, LayerKind, MAX_LAYERS, Merge, ResolveWith, presets,
};
use ui_components::decorations::{
    DecorationFrame, DecorationMode, Geometry, STATIC_TIME, WindowDecorations,
};
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::form::{self, FoldPart};

/// The sections of an effect's options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Sec {
    Look,
    Motion,
    Intensity,
    Place,
}

impl Sec {
    pub(crate) const ALL: [Self; 4] = [Self::Look, Self::Motion, Self::Intensity, Self::Place];

    /// The section option `key` is in.
    pub(crate) fn of(key: &str) -> Self {
        match key {
            "speed" | "twinkle" => Self::Motion,
            "lights" | "density" | "glow" | "opacity" | "width" | "size" | "length" => {
                Self::Intensity
            }
            "edges" | "drop" | "zone" | "glass" => Self::Place,
            _ => Self::Look,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Look => "look",
            Self::Motion => "motion",
            Self::Intensity => "intensity",
            Self::Place => "place",
        }
    }

    /// Open until the user closes it (the look and the motion), or closed until opened.
    fn open_by_default(self) -> bool {
        matches!(self, Self::Look | Self::Motion)
    }
}

/// Where an effect shows (the gallery's groups, the first word of its summary).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Edges,
    Background,
    Corners,
    Screen,
}

impl Place {
    pub(crate) const ALL: [Self; 4] = [Self::Edges, Self::Background, Self::Corners, Self::Screen];

    pub(crate) fn of(kind: LayerKind) -> Self {
        match kind {
            LayerKind::Garland | LayerKind::Neon => Self::Edges,
            LayerKind::Corners | LayerKind::HoloSigns => Self::Corners,
            LayerKind::Glow | LayerKind::Crt | LayerKind::Glitch => Self::Screen,
            _ => Self::Background,
        }
    }

    fn label(self) -> String {
        t(match self {
            Self::Edges => "studio.place_edges",
            Self::Background => "studio.place_background",
            Self::Corners => "studio.place_corners",
            Self::Screen => "studio.place_screen",
        })
    }
}

/// An effect's icon.
pub(crate) fn kind_icon(kind: LayerKind) -> &'static str {
    match kind {
        LayerKind::Garland => "lightbulb",
        LayerKind::Particles => "cloud",
        LayerKind::Corners => "tag",
        LayerKind::Glow => "sun",
        LayerKind::Matrix => "console",
        LayerKind::Starfield => "sparkles",
        LayerKind::Aurora => "layers",
        LayerKind::Fireflies => "pin",
        LayerKind::Bubbles => "globe",
        LayerKind::Fireworks => "flame",
        LayerKind::ShootingStars => "arrow-down",
        LayerKind::Waves => "rows",
        LayerKind::Neon => "square",
        LayerKind::Constellation => "graph",
        LayerKind::Synthwave => "sun",
        LayerKind::Lightning => "zap",
        LayerKind::Raindrops => "droplet",
        LayerKind::Clouds => "cloud",
        LayerKind::Fog => "cloud-fog",
        LayerKind::Butterflies => "butterfly",
        LayerKind::Balloons => "balloon",
        LayerKind::Hearts => "heart",
        LayerKind::Bats => "bat",
        LayerKind::LavaLamp => "lava-lamp",
        LayerKind::Crt => "tv",
        LayerKind::Glitch => "glitch",
        LayerKind::NeonRain => "cloud-rain",
        LayerKind::HoloSigns => "holo-sign",
    }
}

/// What an effect costs, as a tag: its height and the room on each side of its label
/// (logical pixels), and its fill's alpha of its tone.
const COST_H: f32 = 22.0;
const COST_PAD: f32 = 9.0;
const COST_FILL: f32 = 0.14;
/// The decorations' list (logical pixels): after its buttons, before its cards, the drop
/// line's gap from a card and its height.
const AFTER_BUTTONS: f32 = 14.0;
const BEFORE_CARDS: f32 = 10.0;
const DROP_LINE_GAP: f32 = 5.0;
const DROP_LINE_H: f32 = 2.0;
/// No effect yet (logical pixels): the card's height, its icon and its place, its title's top
/// and line, its text's room, its note's top; a note's line; the card's ground (of the text's
/// color) and its border (of the border's).
const EMPTY_H: f32 = 120.0;
const EMPTY_ICON: f32 = 22.0;
const EMPTY_ICON_TOP: f32 = 22.0;
const EMPTY_TITLE_TOP: f32 = 52.0;
const EMPTY_TITLE_H: f32 = 20.0;
const EMPTY_TEXT_ROOM: f32 = 32.0;
const EMPTY_NOTE_TOP: f32 = 76.0;
const NOTE_LINE_H: f32 = 18.0;
const EMPTY_FILL: f32 = 0.02;
const EMPTY_EDGE: f32 = 0.7;

/// What an effect costs, said.
fn cost_label(cost: Cost) -> String {
    t(match cost {
        Cost::Light => "studio.cost_light",
        Cost::Medium => "studio.cost_medium",
    })
}

/// What a row of the menu of an effect does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuItem {
    Duplicate,
    Reset,
    Remove,
}

/// The prefix of an effect's menu rows' ids: `effect:<row>:<effect's index>`.
const MENU_ID: &str = "effect:";

impl MenuItem {
    const ALL: [Self; 3] = [Self::Duplicate, Self::Reset, Self::Remove];

    fn label(self) -> String {
        t(match self {
            Self::Duplicate => "studio.deco_duplicate",
            Self::Reset => "studio.deco_reset",
            Self::Remove => "studio.deco_remove",
        })
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Duplicate => "copy",
            Self::Reset => "rotate-ccw",
            Self::Remove => "trash",
        }
    }

    /// Its name in its row's id.
    fn id(self) -> &'static str {
        match self {
            Self::Duplicate => "duplicate",
            Self::Reset => "reset",
            Self::Remove => "remove",
        }
    }

    /// Effect `i`'s menu, as the app shows menus: duplicate, reset, then remove apart (in
    /// the danger color).
    pub(crate) fn entries(i: usize) -> Vec<ViewMenuEntry> {
        let row = |item: Self| {
            ViewMenuEntry::item(format!("{MENU_ID}{}:{i}", item.id()), item.label())
                .with_icon(item.icon())
                .danger_if(item == Self::Remove)
        };
        vec![row(Self::Duplicate), row(Self::Reset), ViewMenuEntry::Separator, row(Self::Remove)]
    }

    /// The row and the effect a menu row's `id` names (`None`: not an effect's row).
    pub(crate) fn parse(id: &str) -> Option<(usize, Self)> {
        let (item, i) = id.strip_prefix(MENU_ID)?.split_once(':')?;
        let item = Self::ALL.into_iter().find(|m| m.id() == item)?;
        Some((i.parse().ok()?, item))
    }
}

/// An effect being dragged by its handle: which, and where the mouse is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drag {
    pub layer: usize,
    pub y: f32,
}

/// The decorations the preview draws now, and their painter (made again only when they
/// change).
#[derive(Debug)]
pub(crate) struct Live {
    pub decorations: Arc<Decorations>,
    pub painter: Box<dyn WindowDecorations>,
}

/// The draft's decorations as drawn (its settings' values, the layers switched on).
pub(crate) fn resolved(draft: &ThemeDraft) -> Decorations {
    let values: Vec<(String, theming::options::OptionValue)> =
        draft.options.iter().map(|o| (o.id.clone(), o.default.clone())).collect();
    draft.decorations.clone().resolve(ResolveWith {
        values: &values,
        palette: &[],
        dark: rows::dark(draft),
    })
}

/// A thumbnail in the gallery of effects: where it is, the key its painter is kept under
/// while the gallery is open, the effects it shows.
struct GalleryThumb {
    rect: Rect,
    key: String,
    layers: Vec<LayerSpec>,
}

impl Studio {
    /// Whether effect `i`'s card is open.
    pub(crate) fn layer_open(&self, i: usize) -> bool {
        self.open_layers.get(i).copied().unwrap_or(false)
    }

    /// Whether section `sec` of effect `i` is open.
    pub(crate) fn section_open(&self, i: usize, sec: Sec) -> bool {
        self.sections
            .iter()
            .find(|(l, s, _)| *l == i && *s == sec)
            .map_or(sec.open_by_default(), |(_, _, open)| *open)
    }

    pub(crate) fn toggle_section(&mut self, i: usize, sec: Sec) {
        let open = !self.section_open(i, sec);
        self.sections.retain(|(l, s, _)| !(*l == i && *s == sec));
        self.sections.push((i, sec, open));
    }

    /// Effect `i`'s card opened or closed.
    pub(crate) fn toggle_layer(&mut self, i: usize) {
        if self.open_layers.len() <= i {
            self.open_layers.resize(i + 1, false);
        }
        self.open_layers[i] = !self.open_layers[i];
    }

    /// Every card and section opened (the tests, `open-all`).
    pub(crate) fn open_everything(&mut self) {
        let n = self.draft().as_ref().map_or(0, |d| d.decorations.layers.len());
        self.open_layers = vec![true; n];
        self.sections = (0..n).flat_map(|i| Sec::ALL.map(|s| (i, s, true))).collect();
    }

    /// The effects' panel; returns the `y` after it.
    pub(crate) fn paint_decorations(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        (draft, base): (&ThemeDraft, &ThemeDraft),
        y: f32,
    ) -> f32 {
        let ds = col.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let n = draft.decorations.layers.len();
        self.cards_at.clear();
        let mut y =
            self.header((pen, col), y, (("active", "sparkles"), &model::group_name("active")));
        // "Active effects (2)" and "+ Add effect".
        let font = ds.ui_font(type_scale::SECONDARY);
        let label = if n == 0 {
            i18n::tr!("studio.active_count", n = 0)
        } else {
            i18n::tr!("studio.active_of", n = n as i64, max = MAX_LAYERS as i64)
        };
        let count = pen.text.shape_line(&label, &font);
        let bh = px(ds::BUTTON_H);
        draw_text(pen.layer, (&count, (col.x0, ds::optical_baseline(y, bh, &font)), p.text_muted));
        let label = t("studio.add_effect");
        let bw = ds::primary_width(pen.text, &ds, &[&label]);
        let add = Rect::new((col.x0 + col.w - bw, y), (bw, bh));
        let can_add = n < MAX_LAYERS;
        ds::primary_button(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds: &ds },
            (add, &label),
            (can_add, self.hover == Some(Hit::Gallery(true))),
        );
        if can_add {
            self.push_list_hit(add, Hit::Gallery(true));
        }
        y += bh + px(AFTER_BUTTONS);
        if n == 0 {
            y = self.paint_no_effects(pen, col, y);
        }
        for i in 0..n {
            if i > 0 {
                y += px(BEFORE_CARDS);
            }
            y = self.paint_effect((pen, col), (draft, base), (y, i));
        }
        // Where a dragged effect would go.
        if let Some(drag) = self.drag
            && let Some(to) = self.drop_index(drag.y)
            && to != drag.layer
            && to != drag.layer + 1
        {
            let line_y = match self.cards_at.get(to) {
                Some((_, r)) => r.min_y() - px(DROP_LINE_GAP),
                None => self.cards_at.last().map_or(y, |(_, r)| r.max_y() + px(DROP_LINE_GAP)),
            };
            pen.layer.quad(
                Quad::filled(
                    Rect::new((col.x0, line_y - px(DROP_LINE_H / 2.0)), (col.w, px(DROP_LINE_H))),
                    p.accent,
                )
                .rounded(px(DROP_LINE_H / 2.0)),
            );
        }
        if n > 0 {
            y += px(space::LG);
            y = self.paint_overlay_button(pen, col, y);
        }
        if self.decorations.clone().is_some() {
            y = self.paint_performance((pen, col), draft, y);
        }
        y
    }

    /// No effects yet: a line saying so, and where to start.
    fn paint_no_effects(&mut self, pen: &mut Pen<'_, '_>, col: &Column<'_>, y: f32) -> f32 {
        let ds = col.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let h = px(EMPTY_H);
        let r = Rect::new((col.x0, y), (col.w, h));
        pen.layer.quad(
            Quad::filled(r, p.text.with_alpha(EMPTY_FILL))
                .rounded(px(radius::LG))
                .bordered(ds.line(), p.border.with_alpha(EMPTY_EDGE)),
        );
        if let Some(id) = pen.icons.id("sparkles") {
            let side = px(EMPTY_ICON);
            let at = Rect::new(
                ((r.min_x() + (r.size.width - side) / 2.0).round(), r.min_y() + px(EMPTY_ICON_TOP)),
                (side, side),
            );
            ui_kit::draw_icon((pen.layer, pen.icons), (id, at, p.text_muted));
        }
        let font = ds.ui_font(type_scale::FIELD).with_weight(Font::SEMIBOLD);
        let title = pen.text.shape_line(&t("studio.deco_none_title"), &font);
        draw_text(
            pen.layer,
            (
                &title,
                (
                    (r.min_x() + (r.size.width - title.width) / 2.0).round(),
                    ds::optical_baseline(r.min_y() + px(EMPTY_TITLE_TOP), px(EMPTY_TITLE_H), &font),
                ),
                p.text,
            ),
        );
        let small = ds.ui_font(type_scale::LABEL);
        let line =
            ds::ellipsize(pen.text, (&t("studio.deco_empty"), &small), col.w - px(EMPTY_TEXT_ROOM));
        let line = pen.text.shape_line(&line, &small);
        draw_text(
            pen.layer,
            (
                &line,
                (
                    (r.min_x() + (r.size.width - line.width) / 2.0).round(),
                    ds::optical_baseline(r.min_y() + px(EMPTY_NOTE_TOP), px(NOTE_LINE_H), &small),
                ),
                p.text_muted,
            ),
        );
        r.max_y()
    }

    /// The time the effects move at (since the studio started animating; still when asked
    /// or idle).
    pub(crate) fn anim_time(&mut self) -> f32 {
        if !self.animating() {
            return STATIC_TIME;
        }
        let now = kernel::time::now();
        let start = *self.anim_start.get_or_insert(now);
        STATIC_TIME + now.saturating_duration_since(start).as_secs_f32()
    }

    /// Whether the preview's effects move now: asked to, something in them moves, and the
    /// user did something lately (they stop when idle, as the window's).
    pub(crate) fn animating(&self) -> bool {
        if self.preview_still || self.window_away {
            return false;
        }
        let idle = self
            .decorations
            .clone()
            .map_or(Some(ui_components::decorations::IDLE_STOP), |p| p.idle());
        let recent = match (self.last_input, idle) {
            (_, None) => true,
            (Some(at), Some(idle)) => kernel::time::since(at) < idle,
            (None, Some(_)) => false,
        };
        let moves =
            self.live.as_ref().is_some_and(|l| l.decorations.moves()) || self.gallery_moving;
        recent && moves
    }

    /// The preview's decorations for the draft (made again only when they change).
    pub(crate) fn sync_live(&mut self, draft: &ThemeDraft) {
        let wanted = resolved(draft);
        if self.live.as_ref().is_some_and(|l| *l.decorations == wanted) {
            return;
        }
        self.live = None;
        if wanted.is_empty() {
            return;
        }
        let Some(provider) = self.decorations.clone() else { return };
        let decorations = Arc::new(wanted);
        if let Some(painter) = provider.preview(&decorations) {
            self.live = Some(Live { decorations, painter });
        }
    }

    /// "Use these with every theme" (and, once pressed, where they went); returns the `y`
    /// after it.
    pub(crate) fn paint_overlay_button(
        &mut self,
        pen: &mut Pen<'_, '_>,
        col: &Column<'_>,
        y: f32,
    ) -> f32 {
        let ds = &col.ds;
        let px = |v: f32| ds.px(v);
        let label = t("studio.deco_every_theme");
        let w = ds::primary_width(pen.text, ds, &[&label]).min(col.w);
        let r = Rect::new((col.x0, y), (w, px(ds::BUTTON_H)));
        ds::secondary_button(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            (r, &label),
            (true, self.hover == Some(Hit::Overlay)),
        );
        self.push_list_hit(r, Hit::Overlay);
        let note_text = if self.overlay_saved() {
            t("studio.deco_every_theme_done")
        } else {
            t("studio.deco_every_theme_detail")
        };
        note((pen, col), r.max_y() + px(space::SM), &note_text)
    }

    /// A global setting's current choice and its choices (from the decorations' provider).
    pub(crate) fn global_choices(&self, g: Global) -> (Vec<(i64, String)>, i64) {
        let provider = self.decorations.clone();
        match g {
            Global::Mode => {
                let current = provider.as_ref().map(|p| p.mode()).unwrap_or_default();
                let choices = DecorationMode::ALL
                    .iter()
                    .enumerate()
                    .map(|(i, m)| (i as i64, t(&format!("settings.decorations_{}", m.id()))))
                    .collect();
                let at = DecorationMode::ALL.iter().position(|m| *m == current).unwrap_or(0);
                (choices, at as i64)
            }
            Global::Fps => {
                let current =
                    provider.as_ref().map_or(ui_components::decorations::FPS, |p| p.fps());
                let choices = ui_components::decorations::FPS_CHOICES
                    .iter()
                    .map(|f| (i64::from(*f), f.to_string()))
                    .collect();
                (choices, i64::from(current))
            }
            Global::Idle => {
                let current = provider
                    .as_ref()
                    .map_or(Some(ui_components::decorations::IDLE_STOP), |p| p.idle());
                let secs = current.map_or(0, |d| d.as_secs() as i64);
                let choices = ui_components::decorations::IDLE_CHOICES
                    .iter()
                    .map(|s| (*s, ui_components::decorations::idle_label(*s)))
                    .collect();
                (choices, secs)
            }
            Global::ReduceMotion => {
                let on = provider.as_ref().is_none_or(|p| p.respects_system());
                (vec![(0, t("studio.off")), (1, t("studio.on"))], i64::from(on))
            }
        }
    }

    /// A global setting chosen: handed to the decorations' block (saved, every window
    /// follows).
    pub(crate) fn choose_global(&mut self, g: Global, value: i64) {
        use contracts::decorations::{DecorationPace, SetDecorationPace};
        let what = match g {
            Global::Mode => DecorationPace::Mode,
            Global::Fps => DecorationPace::Fps,
            Global::Idle => DecorationPace::Idle,
            Global::ReduceMotion => DecorationPace::FollowSystem,
        };
        self.pending =
            Some(ViewerAction::Ask(ui_components::Asked::new(SetDecorationPace { what, value })));
    }
}

/// The layer a thumbnail's effect is drawn into: clipped to the thumbnail (and the
/// gallery's body).
fn scene_layer_for(scene: &mut Scene, thumb: Rect, body: Rect) -> &mut Layer {
    let clip =
        thumb.intersect(&body).unwrap_or(Rect::new((thumb.min_x(), thumb.min_y()), (0.0, 0.0)));
    scene.push_layer(Some(clip))
}

/// What an effect is set to, in a few words: where it shows, then how dense and how fast.
pub(crate) fn summary(layer: &theming::decorations::DecorationLayer) -> String {
    let spec = &layer.spec;
    let place = match spec.zone() {
        theming::decorations::Zone::Edges => Place::of(spec.kind()).label(),
        theming::decorations::Zone::Panels => t("studio.v_panels"),
        theming::decorations::Zone::Everywhere => t("studio.v_everywhere"),
    };
    let mut parts = vec![place];
    for key in ["density", "lights", "speed", "twinkle"] {
        if let (Some(field), Some(FieldValue::Number(v))) = (spec.kind().field(key), spec.get(key))
            && let FieldKind::Amount(a) = field.kind
        {
            parts.push(rows::amount_words(key, v, a.max()).to_lowercase());
        }
        if parts.len() >= 3 {
            break;
        }
    }
    if !layer.enabled {
        parts.push(t("studio.deco_off").to_lowercase());
    }
    parts.join(" · ")
}

/// A layer's color option's label (and what it follows, if anything).
fn colors_label(draft: &ThemeDraft, i: usize, key: &str) -> String {
    use theming::decorations::BindTo;
    let label = t(&format!("studio.field_{key}"));
    let Some(deco) = draft.decorations.layers.get(i) else { return label };
    match deco.binding(key, 0) {
        Some(BindTo::Option(id)) => {
            let locale = i18n::locale();
            let name = draft
                .options
                .iter()
                .find(|o| o.id == *id)
                .map_or_else(|| id.clone(), |o| o.label.get(&locale).to_owned());
            format!("{label} · {}", i18n::tr!("studio.deco_follows", option = name.as_str()))
        }
        _ => label,
    }
}

/// A muted note under a part, wrapped to the column (two lines at most); returns the `y`
/// after it.
pub(crate) fn note((pen, col): (&mut Pen<'_, '_>, &Column<'_>), y: f32, s: &str) -> f32 {
    let ds = &col.ds;
    let font = ds.ui_font(type_scale::LABEL);
    let line_h = ds.px(NOTE_LINE_H);
    let mut y = y;
    for line in ds::wrap(pen.text, (s, &font), (col.w, 2)) {
        let shaped = pen.text.shape_line(&line, &font);
        draw_text(
            pen.layer,
            (&shaped, (col.x0, ds::optical_baseline(y, line_h, &font)), ds.palette.text_muted),
        );
        y += line_h;
    }
    y
}
