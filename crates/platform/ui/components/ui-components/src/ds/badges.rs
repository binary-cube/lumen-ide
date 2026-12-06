//! Badges and labelled rows: a tone's badge, a name's avatar, a dot on a button, a file's
//! row, a key cap.

mod avatar;
pub use avatar::*;
mod keycaps;
pub use keycaps::*;
mod paint;
use super::*;

/// What [`badge`] draws, and where.
#[derive(Debug, Clone, Copy)]
pub struct BadgeSpec<'a> {
    pub label: &'a str,
    pub x: f32,
    pub mid: f32,
    pub align_right: bool,
    pub tone: Tone,
}

/// A rounded badge with small text (e.g. `Linia 11`, `semantic`), vertically centered on
/// `mid`; `x` is the right edge if `align_right`. Returns the rectangle.
pub fn badge(pen: &mut Pen<'_, '_>, spec: BadgeSpec<'_>) -> Rect {
    let Pen { layer, text, icons, ds: ctx } = pen.lend();
    let BadgeSpec { label, x, mid, align_right, tone } = spec;
    let badge = Badge::new(label).tone(tone);
    if align_right {
        badge.paint_right(&mut Pen { layer, text, icons, ds: ctx }, x, mid)
    } else {
        badge.paint(&mut Pen { layer, text, icons, ds: ctx }, x, mid)
    }
}

/// A badge's height, by name (logical pixels).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum BadgeSize {
    /// 15: a mark after a tab's title.
    Tiny,
    /// 16: a card's tag.
    Small,
    /// 18: a count beside a row's label.
    Medium,
    /// 20: the usual.
    #[default]
    Regular,
    /// A height of the caller's (a pill fitted to a table's row).
    Custom(f32),
}

impl BadgeSize {
    /// Its height (logical pixels).
    pub fn height(self) -> f32 {
        match self {
            Self::Tiny => 15.0,
            Self::Small => 16.0,
            Self::Medium => 18.0,
            Self::Regular => 20.0,
            Self::Custom(h) => h,
        }
    }
}

/// Where a badge's text sits on its height.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum BadgeBaseline {
    /// Optically centered (by the cap height: [`optical_baseline`]).
    #[default]
    Optical,
    /// Centered by the font's ascent and descent.
    Metrics,
    /// On the caller's baseline (a pill among a row's words: the row's).
    At(f32),
}

/// The usual badge's padding on each side, its fill's alpha in a tone and in neutral, and
/// its font (relative to the UI's).
const BADGE_PAD: f32 = 7.0;
const BADGE_FILL: f32 = 0.12;
const BADGE_NEUTRAL_FILL: f32 = 0.05;
const BADGE_FONT: f32 = -1.5;

/// A badge's icon's side by default, and the room between its parts (the icon, the muted
/// run, the label), in logical pixels.
const BADGE_ICON: f32 = 12.0;
const BADGE_PART_GAP: f32 = 4.0;

/// The icon before a badge's text (a lock before "Read-only"): which, how big, its color.
#[derive(Clone, Copy)]
pub struct BadgeIcon<'a> {
    pub icons: &'a icons::Icons,
    pub name: &'a str,
    /// Its side (logical pixels).
    pub size: f32,
    /// Its color; `None`: the label's.
    pub color: Option<Rgba>,
}

impl std::fmt::Debug for BadgeIcon<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BadgeIcon")
            .field("name", &self.name)
            .field("size", &self.size)
            .field("color", &self.color)
            .finish_non_exhaustive()
    }
}

/// A badge, as configured: a rounded pill with a small label in a tone. Its defaults are
/// [`badge`]'s; each option changes only what a place asks for. Sizes in logical pixels,
/// times [`Self::zoom`].
///
/// ```ignore
/// Badge::new("3").size(BadgeSize::Medium).centered().min_width(18.0).paint_right(…);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Badge<'a> {
    pub label: &'a str,
    pub tone: Tone,
    /// The text's color, and its fill's base, over the tone's.
    pub color: Option<Rgba>,
    /// The fill's own color, over the one made from the color.
    pub fill: Option<Rgba>,
    /// The fill's alpha over the color (by default 0.12; 0.05 of the text in neutral).
    pub fill_alpha: Option<f32>,
    pub size: BadgeSize,
    /// The room on each side of the label.
    pub pad: f32,
    /// The narrowest it gets (a count's round pill).
    pub min_width: f32,
    /// The corners' radius; `None`: half the height (a pill).
    pub radius: Option<f32>,
    /// The label centered (a count), else from the left after the padding.
    pub centered: bool,
    /// The label in bold.
    pub bold: bool,
    /// The label's font size (relative to the UI's).
    pub font_delta: f32,
    /// The label's font, over the one made from the size and the weight.
    pub font: Option<&'a Font>,
    pub baseline: BadgeBaseline,
    /// What its sizes are multiplied by (a bar zoomed apart from the UI).
    pub zoom: f32,
    /// An outline in this color, a line wide (a chip over a card); `None`: none.
    pub border: Option<Rgba>,
    /// An icon before its text; `None`: none.
    pub icon: Option<BadgeIcon<'a>>,
    /// A muted run before the label (a figure's name before its value: `rows 1 204`).
    pub lead: Option<&'a str>,
    /// The muted run's font; `None`: the label's.
    pub lead_font: Option<&'a Font>,
    /// The icon's size and color asked before its icon was given (applied when it is, so
    /// the order of the calls doesn't matter).
    icon_wanted: (Option<f32>, Option<Rgba>),
}

impl<'a> Badge<'a> {
    /// The usual badge (neutral, 20 high).
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            tone: Tone::Neutral,
            color: None,
            fill: None,
            fill_alpha: None,
            size: BadgeSize::Regular,
            pad: BADGE_PAD,
            min_width: 0.0,
            radius: None,
            centered: false,
            bold: false,
            font_delta: BADGE_FONT,
            font: None,
            baseline: BadgeBaseline::Optical,
            zoom: 1.0,
            border: None,
            icon: None,
            lead: None,
            lead_font: None,
            icon_wanted: (None, None),
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Its text in `color`, the fill made from it.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    /// Its fill in `fill`.
    pub fn fill(mut self, fill: Rgba) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Its fill at `alpha` of its color.
    pub fn fill_alpha(mut self, alpha: f32) -> Self {
        self.fill_alpha = Some(alpha);
        self
    }

    pub fn size(mut self, size: BadgeSize) -> Self {
        self.size = size;
        self
    }

    /// The room on each side of the label.
    pub fn pad(mut self, pad: f32) -> Self {
        self.pad = pad;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// The label centered (a count).
    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    /// The label's font size (relative to the UI's).
    pub fn font_delta(mut self, delta: f32) -> Self {
        self.font_delta = delta;
        self
    }

    /// The label in `font`.
    pub fn font(mut self, font: &'a Font) -> Self {
        self.font = Some(font);
        self
    }

    pub fn baseline(mut self, baseline: BadgeBaseline) -> Self {
        self.baseline = baseline;
        self
    }

    /// Its sizes times `zoom`.
    pub fn zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom;
        self
    }

    /// Outlined in `color`, a line wide.
    pub fn border(mut self, color: Rgba) -> Self {
        self.border = Some(color);
        self
    }

    /// Icon `name` of `icons` before its text, 12 high, in the label's color.
    pub fn icon(mut self, icons: &'a icons::Icons, name: &'a str) -> Self {
        let (size, color) = self.icon_wanted;
        self.icon = Some(BadgeIcon { icons, name, size: size.unwrap_or(BADGE_ICON), color });
        self
    }

    /// Its icon `size` high (logical pixels).
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_wanted.0 = Some(size);
        if let Some(icon) = &mut self.icon {
            icon.size = size;
        }
        self
    }

    /// Its icon in `color`, apart from the label's.
    pub fn icon_color(mut self, color: Rgba) -> Self {
        self.icon_wanted.1 = Some(color);
        if let Some(icon) = &mut self.icon {
            icon.color = Some(color);
        }
        self
    }

    /// A muted run `lead` before the label.
    pub fn lead(mut self, lead: &'a str) -> Self {
        self.lead = Some(lead);
        self
    }

    /// The muted run in `font`.
    pub fn lead_font(mut self, font: &'a Font) -> Self {
        self.lead_font = Some(font);
        self
    }
}

/// What a count means: its color by meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeKind {
    /// Something to do (changes, uploads): the accent.
    #[default]
    Count,
    /// Something to look at: the warning color.
    Warning,
    /// Something failed: the error color.
    Error,
}

/// A dot on a button's icon corner (see [`dot_badge`]): there is something (files to
/// upload, changes), its count in the button's tooltip.
#[derive(Debug, Clone, Copy)]
pub struct DotBadge {
    pub kind: BadgeKind,
    /// The button is lit with the accent: the dot white.
    pub lit: bool,
    /// What is behind the button: the ring that sets it apart from the icon.
    pub outline: Rgba,
}

/// A dot badge's diameter, logical pixels.
pub const DOT_BADGE: f32 = 9.0;

/// A small dot centered on an icon's top right corner `at`, its color by meaning, with a
/// 2 px ring in what's behind (`outline`) so it reads cut out of the icon; on whole pixels,
/// scaled with the zoom. Returns its rectangle (without the ring).
pub fn dot_badge((layer, ctx): (&mut Layer, &Ctx<'_>), at: Point, badge: DotBadge) -> Rect {
    let DotBadge { kind, lit, outline } = badge;
    let p = ctx.palette;
    let tone = match kind {
        BadgeKind::Count => p.accent,
        BadgeKind::Warning => crate::severity::Level::Warning.color(p),
        BadgeKind::Error => crate::severity::Level::Critical.color(p),
    };
    let d = ctx.px(DOT_BADGE);
    let ring = ctx.px(2.0).max(1.0);
    let rect = Rect::new(((at.x - d / 2.0).round(), (at.y - d / 2.0).round()), (d, d));
    let outer =
        Rect::new((rect.min_x() - ring, rect.min_y() - ring), (d + 2.0 * ring, d + 2.0 * ring));
    layer.quad(Quad::filled(outer, ctx.fade(outline)).rounded(outer.size.height / 2.0));
    let fill = if lit { Rgba::WHITE } else { tone };
    layer.quad(Quad::filled(rect, ctx.fade(fill)).rounded(d / 2.0));
    rect
}

/// A plain round dot of `diameter` (logical pixels) centered on `center`, in `color` (the
/// current branch, a lane's node, a state): on whole pixels, scaled with the zoom. Returns its
/// rectangle.
pub fn dot(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    (center, diameter): (Point, f32),
    color: Rgba,
) -> Rect {
    let d = ctx.px(diameter);
    let rect = Rect::new(((center.x - d / 2.0).round(), (center.y - d / 2.0).round()), (d, d));
    layer.quad(Quad::filled(rect, ctx.fade(color)).rounded(d / 2.0));
    rect
}

/// [`dot`] cut out of what it stands on (an icon's corner): ringed `ring` logical pixels
/// wide in each of `behind`, drawn in order (the surface, then a row's light over it).
/// Returns the dot's rectangle (without the ring).
pub fn ringed_dot(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    (center, (diameter, ring)): (Point, (f32, f32)),
    (color, behind): (Rgba, &[Rgba]),
) -> Rect {
    for back in behind {
        dot((&mut *layer, ctx), (center, diameter + 2.0 * ring), *back);
    }
    dot((layer, ctx), (center, diameter), color)
}

/// A file in a list (what's to upload, what changed): its state's mark (`M`, `A`, `!`…) in
/// its color, its name, its folder dimmed (cut in the middle), and a tag on the right (why
/// it's there), all cut with "…" to fit.
#[derive(Debug, Clone, Copy)]
pub struct FileRow<'a> {
    /// The path, relative (`src/app/Main.php`), `/`-separated.
    pub path: &'a str,
    pub mark: &'a str,
    pub color: Rgba,
    pub tag: Option<(&'a str, Tone)>,
}

/// Paints `row` in `rect` (the row without its buttons), vertically centered.
pub fn file_row(pen: &mut Pen<'_, '_>, rect: Rect, row: FileRow<'_>) {
    let Pen { layer, text, icons, ds: ctx } = pen.lend();
    let (font, small) = (ctx.ui_font(0.0), ctx.ui_font(-1.0));
    let (top, h) = (rect.min_y(), rect.size.height);
    let mark = text.shape_line(row.mark, &small.clone().with_weight(Font::SEMIBOLD));
    let mark_x = rect.min_x() + ctx.px(4.0);
    draw_text(layer, (&mark, (mark_x, optical_baseline(top, h, &small)), ctx.fade(row.color)));
    let mut right = rect.max_x();
    if let Some((tag, tone)) = row.tag {
        // Cut only when it doesn't fit (a text made only then).
        let (tag_font, tag_room) = (ctx.ui_font(-1.5), (rect.size.width * 0.4).max(0.0));
        let cut;
        let tag = if text.shape_line(tag, &tag_font).width <= tag_room {
            tag
        } else {
            cut = ellipsize(text, (tag, &tag_font), tag_room);
            cut.as_str()
        };
        if !tag.is_empty() {
            let mid = top + h / 2.0;
            let spec = BadgeSpec { label: tag, x: right, mid, align_right: true, tone };
            right =
                badge(&mut Pen { layer, text, icons, ds: ctx }, spec).min_x() - ctx.px(space::MD);
        }
    }
    let (folder, name) = row.path.rsplit_once('/').unwrap_or(("", row.path));
    let x = rect.min_x() + ctx.px(26.0);
    let baseline = optical_baseline(top, h, &font);
    let (name_w, _) = draw_ellipsized(
        (layer, text),
        (name, &font, ctx.fade(ctx.palette.text)),
        ((x, baseline), (right - x).max(0.0)),
    );
    let fx = x + name_w + ctx.px(space::MD);
    if !folder.is_empty() && right - fx > ctx.px(24.0) {
        let folder = ellipsize_middle(text, (folder, &small), right - fx);
        let shaped = text.shape_line(&folder, &small);
        let muted = ctx.fade(ctx.palette.text_muted);
        draw_text(layer, (&shaped, (fx, optical_baseline(top, h, &small)), muted));
    }
}

/// A corner of an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

/// What [`glass_badge`] draws: an icon on its tile, a title and what it's about, on a pane of
/// frosted glass in a corner. Not a notification: it only says what's on screen.
#[derive(Debug, Clone, Copy)]
pub struct GlassBadge<'a> {
    /// The icon's name in the app's set.
    pub icon: &'a str,
    /// A picture shown instead of the icon, larger and on no tile (the app's logo).
    pub image: Option<&'a render_api::ImageData>,
    pub title: &'a str,
    /// The smaller line under the title.
    pub detail: Option<&'a str>,
    pub corner: Corner,
    /// How far from the corner (logical pixels).
    pub margin: f32,
    /// What the glass and the words are tinted with (light over a dark screen).
    pub tint: Rgba,
    /// How much of it shows (0..1).
    pub opacity: f32,
}

impl<'a> GlassBadge<'a> {
    /// A light pane in the bottom right corner.
    pub fn new(icon: &'a str, title: &'a str) -> Self {
        Self {
            icon,
            image: None,
            title,
            detail: None,
            corner: Corner::default(),
            margin: 24.0,
            tint: Rgba::WHITE,
            opacity: 1.0,
        }
    }
}

/// Where a pane of `size` goes in `area`, `margin` from `corner`.
pub fn in_corner(area: Rect, size: (f32, f32), (corner, margin): (Corner, f32)) -> Point {
    let (left, top) = (area.min_x() + margin, area.min_y() + margin);
    let (right, bottom) = (area.max_x() - margin - size.0, area.max_y() - margin - size.1);
    match corner {
        Corner::TopLeft => Point::new(left, top),
        Corner::TopRight => Point::new(right, top),
        Corner::BottomLeft => Point::new(left, bottom),
        Corner::BottomRight => Point::new(right, bottom),
    }
}

/// A glass badge's picture (its side), padding and the gap after the picture.
fn glass_badge_parts(ctx: &Ctx<'_>, badge: &GlassBadge<'_>) -> (f32, f32, f32) {
    let tile = ctx.px(if badge.image.is_some() { 40.0 } else { 32.0 });
    (tile, ctx.px(10.0), ctx.px(11.0))
}

/// The size [`glass_badge`] draws `badge` at (physical pixels).
pub fn glass_badge_size(
    text: &mut TextSystem,
    ctx: &Ctx<'_>,
    badge: &GlassBadge<'_>,
) -> (f32, f32) {
    let title = text.shape_line(badge.title, &ctx.ui_font(0.5).with_weight(Font::SEMIBOLD));
    let detail = badge.detail.map_or(0.0, |d| text.shape_line(d, &ctx.ui_font(-1.5)).width);
    let (tile, pad, gap) = glass_badge_parts(ctx, badge);
    let words = title.width.max(detail);
    ((pad + tile + gap + words + ctx.px(16.0)).round(), (pad * 2.0 + tile).round())
}

/// Draws `badge` in `area`. The frost is painted, not a backdrop blur: a blur would keep a copy
/// of the window for as long as the pane is up. Returns the pane.
pub fn glass_badge(pen: &mut Pen<'_, '_>, area: Rect, badge: &GlassBadge<'_>) -> Rect {
    let Pen { layer, text, icons, ds: ctx } = pen.lend();
    let px = |v: f32| ctx.px(v);
    let shown = |alpha: f32| badge.tint.with_alpha(alpha * badge.opacity);
    let title_font = ctx.ui_font(0.5).with_weight(Font::SEMIBOLD);
    let detail_font = ctx.ui_font(-1.5);
    let title = text.shape_line(badge.title, &title_font);
    let detail = badge.detail.map(|d| text.shape_line(d, &detail_font));
    let (tile, pad, gap) = glass_badge_parts(ctx, badge);
    let size = glass_badge_size(text, ctx, badge);
    let at = in_corner(area, size, (badge.corner, px(badge.margin)));
    let (x, y) = (at.x.round(), at.y.round());
    let pane = Rect::new((x, y), (size.0, size.1));
    // Painted frost: a badge may stay up for hours (the dimmed screen).
    let look =
        crate::screen_widgets::GlassLook { tint: badge.tint, opacity: badge.opacity, night: false };
    crate::screen_widgets::glass_pane((layer, ctx), pane, look);
    let tile_at = Rect::new((x + pad, y + pad), (tile, tile));
    if let Some(image) = badge.image {
        layer.images.push(render_api::ImageInstance::new(
            image.clone(),
            tile_at,
            badge.opacity.clamp(0.0, 1.0),
        ));
    } else {
        layer.quad(Quad::filled(tile_at, shown(0.1)).rounded(px(radius::LG)));
    }
    if let Some(id) = icons.id(badge.icon).filter(|_| badge.image.is_none()) {
        let side = px(18.0);
        let inset = ((tile - side) / 2.0).round();
        let icon = Rect::new((tile_at.min_x() + inset, tile_at.min_y() + inset), (side, side));
        ui_kit::draw_icon((layer, icons), (id, icon, shown(0.9)));
    }
    let words_x = tile_at.max_x() + gap;
    match &detail {
        Some(detail) => {
            let line = tile / 2.0;
            draw_text(
                layer,
                (&title, (words_x, optical_baseline(y + pad, line, &title_font)), shown(0.92)),
            );
            let below = y + pad + line;
            draw_text(
                layer,
                (detail, (words_x, optical_baseline(below, line, &detail_font)), shown(0.58)),
            );
        }
        None => {
            draw_text(
                layer,
                (&title, (words_x, optical_baseline(y + pad, tile, &title_font)), shown(0.92)),
            );
        }
    }
    pane
}

/// A sign badge's side (a changed file's state), logical pixels.
pub const CHANGE_BADGE: f32 = 16.0;

/// A sign on a small rounded square: its icon over its fill (a changed file's state, any
/// short state told by a picture), drawn by [`sign_badge`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sign {
    pub icon: icons::IconId,
    pub fill: Rgba,
}

impl Sign {
    /// A changed file's state's sign (`None`: the icon set lacks it).
    pub fn of_change(
        state: crate::changed_files::ChangeState,
        (icons, p): (&icons::Icons, &Palette),
    ) -> Option<Self> {
        let (fill, icon) = change_badge_look(state, p);
        Some(Self { icon: icons.id(icon)?, fill })
    }
}

/// `sign` as a small rounded square in its fill with its icon over it, in `rect` (a square,
/// on whole pixels); its ink dark or light as the fill asks ([`sign_on`]).
pub fn sign_badge(
    (layer, icons, ctx): (&mut Layer, &icons::Icons, &Ctx<'_>),
    rect: Rect,
    sign: Sign,
) {
    let r = ctx.px(radius::SM).min(rect.size.height / 2.0);
    layer.quad(Quad::filled(rect, ctx.fade(sign.fill)).rounded(r));
    let s = (rect.size.height * SIGN_SHARE).round();
    let at = Rect::new(
        (
            (rect.min_x() + (rect.size.width - s) / 2.0).round(),
            (rect.min_y() + (rect.size.height - s) / 2.0).round(),
        ),
        (s, s),
    );
    ui_kit::draw_icon((layer, icons), (sign.icon, at, ctx.fade(sign_on(sign.fill))));
}

/// A sign's icon's share of its badge's side.
const SIGN_SHARE: f32 = 0.72;

/// A changed file's state as a small rounded square in its color (the theme's
/// `vcs.badge.*`) with its sign over it (`…` modified, `+` added, `−` deleted, `→` renamed,
/// `?` untracked, `!` conflicted), in `rect` (a square, on whole pixels).
pub fn change_badge(
    (layer, icons, ctx): (&mut Layer, &icons::Icons, &Ctx<'_>),
    rect: Rect,
    state: crate::changed_files::ChangeState,
) {
    if let Some(sign) = Sign::of_change(state, (icons, ctx.palette)) {
        sign_badge((layer, icons, ctx), rect, sign);
    }
}

/// A state's badge color and the icon of its sign.
pub fn change_badge_look(
    state: crate::changed_files::ChangeState,
    p: &Palette,
) -> (Rgba, &'static str) {
    use crate::changed_files::ChangeState;
    let b = &p.vcs_badges;
    match state {
        ChangeState::Modified => (b.modified, "mark-modified"),
        ChangeState::Added => (b.added, "mark-added"),
        ChangeState::Deleted => (b.deleted, "mark-deleted"),
        ChangeState::Renamed => (b.renamed, "mark-renamed"),
        ChangeState::Untracked => (b.untracked, "mark-untracked"),
        ChangeState::Conflicted => (b.conflicted, "mark-conflicted"),
        ChangeState::Failed => (p.warning, "mark-conflicted"),
    }
}

/// A sign's ink on a light fill: nearly black.
const SIGN_DARK: Rgba = Rgba::rgb(0x1f2329);

/// The sign's color over `fill`: white on a dark fill, nearly black on a light one.
pub fn sign_on(fill: Rgba) -> Rgba {
    let luminance = 0.2126 * fill.r + 0.7152 * fill.g + 0.0722 * fill.b;
    if luminance > 0.6 { SIGN_DARK } else { Rgba::WHITE }
}

/// A side mark's width (logical pixels): thin enough to read as a mark, not a block.
const SIDE_MARK_WIDTH: f32 = 3.0;

/// Where a [`side_mark`] sits in its area (logical pixels): in from the area's left edge, and in
/// from its top and bottom. The default is a tree's row's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SideMark {
    pub left: f32,
    pub inset: f32,
}

impl Default for SideMark {
    fn default() -> Self {
        Self { left: 2.0, inset: 7.0 }
    }
}

/// A colored mark down the left of `area` (a row's color, a card's severity), round-ended,
/// placed as `at` says. Returns where it was drawn.
pub fn side_mark(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    area: Rect,
    (color, at): (Rgba, SideMark),
) -> Rect {
    let r = Rect::new(
        (area.min_x() + ctx.px(at.left), area.min_y() + ctx.px(at.inset)),
        (ctx.px(SIDE_MARK_WIDTH), area.size.height - ctx.px(2.0 * at.inset)),
    );
    layer.quad(Quad::filled(r, color).rounded(ctx.px(SIDE_MARK_WIDTH / 2.0)));
    r
}

/// An icon tile's side and its icon's (logical pixels): a window's header sign.
const ICON_TILE: f32 = 30.0;
const ICON_TILE_ICON: f32 = 16.0;
/// How much of the accent an icon tile's ground takes.
const ICON_TILE_ALPHA: f32 = 0.14;

/// An icon in a tile of the accent (a window's header sign: a jump's, a choice's), from `x`,
/// centered on `mid`. Returns the tile.
pub fn icon_tile(
    (layer, icons, ctx): (&mut Layer, &icons::Icons, &Ctx<'_>),
    (x, mid): (f32, f32),
    icon: &str,
) -> Rect {
    let p = ctx.palette;
    let tile = ctx.px(ICON_TILE);
    let r = Rect::new((x, (mid - tile / 2.0).round()), (tile, tile));
    layer.quad(
        Quad::filled(r, ctx.fade(p.accent.with_alpha(ICON_TILE_ALPHA)))
            .rounded(ctx.px(radius::SM + 1.0)),
    );
    if let Some(id) = icons.id(icon) {
        let s = ctx.px(ICON_TILE_ICON);
        let at = Rect::new((r.min_x() + (tile - s) / 2.0, r.min_y() + (tile - s) / 2.0), (s, s));
        ui_kit::draw_icon((layer, icons), (id, at, ctx.fade(p.accent)));
    }
    r
}

/// How much of its tone's color a band's ground takes.
const BAND_ALPHA: f32 = 0.10;

/// The ground of a band saying something in a tone (a change waiting to be applied in the
/// accent): its tone's color, faint, its corners `corner` (logical pixels). What it says is
/// drawn over it.
pub fn tone_band(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    r: Rect,
    (tone, corner): (super::Tone, f32),
) {
    let color = tone.color(ctx.palette).with_alpha(BAND_ALPHA);
    layer.quad(Quad::filled(r, ctx.fade(color)).rounded(ctx.px(corner)));
}

/// The ground of a band saying something can't be undone or has gone (rows to be deleted, a
/// production write to confirm, a process that ended): the danger color, faint, its corners
/// `corner` (logical pixels). What it says is drawn over it.
pub fn danger_band((layer, ctx): (&mut Layer, &Ctx<'_>), r: Rect, corner: f32) {
    tone_band((layer, ctx), r, (super::Tone::Danger, corner));
}
