//! The interface design system: the tokens (spacing, radii, shadows, typography) and
//! the base components used by all panels — floating surfaces
//! (popover, dialog), dimmed backdrop, code pills, badges, circled icons,
//! separators, key footers, empty states.
//!
//! Everything takes its colors from [`Palette`] (hence from the theme) and sizes from the
//! scale factor; components draw into a given [`Layer`] and return what they occupied,
//! stateless.

use kernel::{Point, Rect, Rgba};
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_kit::{KeyHint, draw_text, draw_text_within, paint_key_hints};

use crate::backdrop::BackdropRole;
use crate::palette::Palette;

mod badges;
mod brand;
mod button;
mod button_row;
mod choices;
mod controls;
mod dropdown;
mod feedback;
mod info_pill;
mod notch;
mod number;
mod place;
mod progress;
mod scroll;
mod search;
mod segmented;
mod stepper;
mod text;
mod toggles;
pub use badges::*;
pub use brand::*;
pub use button::*;
pub use button_row::*;
pub use choices::*;
pub use controls::*;
pub use dropdown::*;
pub use feedback::*;
pub use info_pill::*;
pub use notch::*;
pub use number::*;
pub use place::*;
pub use progress::*;
pub use scroll::*;
pub use search::*;
pub use segmented::*;
pub use stepper::*;
pub use text::*;
pub use toggles::*;

/// How faintly a band set apart from what it's under is tinted (the text's alpha): a
/// footer, a bar, a group's card.
pub const BAND_TINT: f32 = 0.022;

/// The space between a popover (pickers, menus opened from a button or the status bar)
/// and what it is anchored to (logical pixels): the same everywhere.
pub const POPOVER_GAP: f32 = 10.0;

/// Spacing, in logical pixels (4 / 8 scale).
pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
}

/// The interface's type scale: what [`Ctx::ui_font`] adds to the user's base size, by role
/// (`docs/ui/tokens.md`). A view names the step, never the number.
pub mod type_scale {
    /// Reading text.
    pub const BODY: f32 = 0.0;
    /// A field's value.
    pub const FIELD: f32 = -0.5;
    /// Secondary text (a detail, a row's second line).
    pub const SECONDARY: f32 = -1.0;
    /// Labels and axis ticks.
    pub const LABEL: f32 = -1.5;
    /// Small print (a key cap, a hint).
    pub const SMALL: f32 = -2.0;
    /// Counts in badges.
    pub const COUNT: f32 = -2.5;
    /// The smallest text (a mark's letter).
    pub const TINY: f32 = -3.0;
    /// Text a little over the body's (an emphasized value).
    pub const HEADING_XS: f32 = 0.5;
    /// A small title (a card's, a section's).
    pub const HEADING_SM: f32 = 1.0;
    pub const HEADING_MD: f32 = 1.5;
    pub const HEADING_LG: f32 = 2.0;
    /// A page's title.
    pub const HEADING_XL: f32 = 3.0;
    /// Display sizes: a big figure, a welcome's title.
    pub const DISPLAY_SM: f32 = 4.0;
    pub const DISPLAY_MD: f32 = 5.0;
    pub const DISPLAY_LG: f32 = 6.0;
    pub const DISPLAY_XL: f32 = 7.0;
}

/// Corner radii, in logical pixels.
pub mod radius {
    /// The workbench's cards (the editor's, the side panels').
    pub const CARD: f32 = 10.0;
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 9.0;
    pub const LG: f32 = 12.0;
    pub const XL: f32 = 16.0;
}

/// How "high" a surface floats (shadow size and intensity).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevation {
    /// Tooltips, floating pills.
    Low,
    /// Popovers, menus, cards next to the cursor.
    Medium,
    /// Dialogs, the command palette, search.
    High,
}

/// A component's tone (the accent color).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Danger,
    /// Something to keep in mind (a transaction left open).
    Warning,
    /// All good (a copy the same as the server's).
    Success,
}

impl Tone {
    pub fn color(self, p: &Palette) -> Rgba {
        match self {
            Self::Neutral => p.text_muted,
            Self::Accent => p.accent,
            Self::Danger => p.danger,
            Self::Warning => p.warning,
            Self::Success => crate::tag_colors::named("green", p).unwrap_or(p.vcs_added),
        }
    }
}

/// The scale factor and opacity (for animated appearances) used for drawing.
#[derive(Debug, Clone, Copy)]
pub struct Ctx<'a> {
    pub palette: &'a Palette,
    pub scale: f32,
    /// 0..1, multiplies all colors (fade).
    pub opacity: f32,
}

impl<'a> Ctx<'a> {
    pub fn new(palette: &'a Palette, scale: f32) -> Self {
        Self { palette, scale, opacity: 1.0 }
    }

    pub fn with_opacity(self, opacity: f32) -> Self {
        Self { opacity, ..self }
    }

    /// Logical → physical pixels, rounded.
    pub fn px(&self, v: f32) -> f32 {
        (v * self.scale).round()
    }

    /// Line thickness (1 logical pixel, at least 1 physical).
    pub fn line(&self) -> f32 {
        self.scale.round().max(1.0)
    }

    pub fn fade(&self, c: Rgba) -> Rgba {
        c.with_alpha(c.a * self.opacity)
    }

    pub fn ui_font(&self, delta: f32) -> Font {
        Font::new(self.palette.ui_font.clone(), self.px(self.palette.ui_font_size + delta))
    }

    pub fn code_font(&self, delta: f32) -> Font {
        Font::new(self.palette.code_font.clone(), self.px(self.palette.code_font_size + delta))
    }
}

/// The baseline that *optically* centers text in a row of height `height` starting
/// at `top`: by cap height (~0.72 em), not by ascent / descent (which makes
/// small text look like it sags in short pills).
pub fn optical_baseline(top: f32, height: f32, font: &Font) -> f32 {
    (top + (height + font.size * 0.72) / 2.0).round()
}

/// A floating surface: soft layered shadow, background, thin border.
pub fn surface((layer, ctx): (&mut Layer, &Ctx<'_>), rect: Rect, (elevation, r): (Elevation, f32)) {
    surface_with((layer, ctx), rect, ((elevation, r), ctx.palette.popup_background));
}

/// A floating surface with its own background (e.g. the code hover card's).
pub fn surface_with(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    rect: Rect,
    ((elevation, r), background): ((Elevation, f32), Rgba),
) {
    let p = ctx.palette;
    // The shadow: a "blur" approximated by concentric low-opacity layers that
    // accumulate toward the center (no hard edges). (radius, downward offset, total opacity)
    let (blur, offset, strength) = match elevation {
        Elevation::Low => (6.0, 1.0, 0.10),
        Elevation::Medium => (14.0, 3.0, 0.14),
        Elevation::High => (32.0, 10.0, 0.18),
    };
    const STEPS: usize = 10;
    let blur = ctx.px(blur);
    for i in (1..=STEPS).rev() {
        let k = i as f32 / STEPS as f32;
        let spread = blur * k;
        let shadow = Rect::new(
            (rect.min_x() - spread, rect.min_y() - spread + ctx.px(offset) * k),
            (rect.size.width + 2.0 * spread, rect.size.height + 2.0 * spread),
        );
        let color = p.shadow.with_alpha(p.shadow.a * strength / STEPS as f32);
        layer.quad(Quad::filled(shadow, ctx.fade(color)).rounded(ctx.px(r) + spread));
    }
    layer.quad(
        Quad::filled(rect, ctx.fade(background))
            .rounded(ctx.px(r))
            .bordered(ctx.line(), ctx.fade(p.popup_border)),
    );
}

/// The keyboard's focus ring around `rect` (corner radius `r`, physical pixels): a 2 px
/// accent outline just outside it, the same on every control that takes the keys
/// ([`FocusRing::CONTROL`]).
pub fn focus_ring((layer, ctx): (&mut Layer, &Ctx<'_>), rect: Rect, r: f32) {
    FocusRing::CONTROL.paint((layer, ctx), rect, r);
}

/// Where the keyboard is, outlined in the theme's accent: how wide, how strong, and on which
/// side of the edge. [`Self::CONTROL`] for a control taking the keys, [`Self::AREA`] for a
/// whole area having them (a panel clicked into).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusRing {
    /// Its width (logical pixels; at least a physical one).
    pub width: f32,
    /// The accent's alpha.
    pub alpha: f32,
    /// Drawn within the edge (an area touching its neighbours), else just outside it.
    pub inside: bool,
}

impl FocusRing {
    /// A control's: 2 px just outside it, the accent at 60 %.
    pub const CONTROL: Self = Self { width: 2.0, alpha: 0.6, inside: false };
    /// A whole area's (a panel having the keyboard): fine and quiet, one pixel within its
    /// edge, the accent at 45 % — seen, never in the way, in any theme.
    pub const AREA: Self = Self { width: 1.0, alpha: 0.45, inside: true };

    /// Drawn around `rect` (corner radius `r`, physical pixels).
    pub fn paint(&self, (layer, ctx): (&mut Layer, &Ctx<'_>), rect: Rect, r: f32) {
        let ring = (self.width * ctx.scale).round().max(1.0);
        let (outline, radius) = if self.inside {
            (rect, r)
        } else {
            let outer = Rect::new(
                (rect.min_x() - ring, rect.min_y() - ring),
                (rect.size.width + 2.0 * ring, rect.size.height + 2.0 * ring),
            );
            (outer, r + ring)
        };
        layer.quad(
            Quad::filled(outline, Rgba::TRANSPARENT)
                .rounded(radius)
                .bordered(ring, ctx.fade(ctx.palette.accent.with_alpha(self.alpha))),
        );
    }
}

/// Where the keys are, outlined once: a view moving them between its parts (Tab) draws the
/// keys' ring only around a part that shows nothing of its own (a button, a card) — a part
/// that shows it itself (a row by its edge, `RowHighlight::keyed`; a field by its lit border
/// and its caret) says so while it paints, and gets no ring around it (two edges look
/// doubled). At the paint's start [`Self::begin`], each part that shows it [`Self::shown`],
/// at the end [`Self::paint`].
#[derive(Debug, Default)]
pub struct KeysRing {
    shown: std::cell::Cell<bool>,
}

impl KeysRing {
    /// A new paint: nothing has shown the keys yet.
    pub fn begin(&self) {
        self.shown.set(false);
    }

    /// A part showed where the keys are itself (its edge, its border): no ring around it.
    pub fn shown(&self) {
        self.shown.set(true);
    }

    /// A part showed it this paint.
    pub fn is_shown(&self) -> bool {
        self.shown.get()
    }

    /// The ring around `rect` (corner radius `r`, physical pixels), unless a part showed the
    /// keys itself.
    pub fn paint(&self, (layer, ctx): (&mut Layer, &Ctx<'_>), rect: Rect, r: f32) {
        if !self.is_shown() {
            FocusRing::CONTROL.paint((layer, ctx), rect, r);
        }
    }
}

/// The backdrop under a modal or a dialog (the palette's style), over `viewport`, fading
/// with the context's opacity.
pub fn backdrop(layer: &mut Layer, ctx: &Ctx<'_>, viewport: Rect) {
    backdrop_faded((layer, ctx), (viewport, None), (BackdropRole::Dialog, ctx.opacity));
}

/// The backdrop under `role`'s window over `area`, `shown` of it (0..1: its animation),
/// leaving `hole` clear (the window's own buttons, on Windows). Draw it first in the
/// overlay's layer.
pub fn backdrop_faded(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    (area, hole): (Rect, Option<Rect>),
    (role, shown): (BackdropRole, f32),
) {
    let style = &ctx.palette.backdrop;
    let tint = style.tint(role);
    let tint = tint.with_alpha(tint.a * shown);
    let radius = style.blur_radius(ctx.scale);
    for part in around(area, hole) {
        // Glass: the window behind blurred first (as much of it as is shown), the color over.
        if let Some(radius) = radius {
            layer.backdrop_blur(part, radius, shown);
        }
        layer.quad(Quad::filled(part, tint));
    }
}

/// `area` without `hole` (a rectangle inside it): the parts around it, at most four.
pub fn around(area: Rect, hole: Option<Rect>) -> Vec<Rect> {
    let Some(h) = hole.filter(|h| h.size.width > 0.0 && h.size.height > 0.0) else {
        return vec![area];
    };
    let parts = [
        Rect::new((area.min_x(), area.min_y()), (area.size.width, h.min_y() - area.min_y())),
        Rect::new((area.min_x(), h.min_y()), (h.min_x() - area.min_x(), h.size.height)),
        Rect::new((h.max_x(), h.min_y()), (area.max_x() - h.max_x(), h.size.height)),
        Rect::new((area.min_x(), h.max_y()), (area.size.width, area.max_y() - h.max_y())),
    ];
    parts.into_iter().filter(|r| r.size.width > 0.0 && r.size.height > 0.0).collect()
}

/// A list row's background: the one chosen (under the keys) in an accent tint, the one under
/// the mouse in a faint one — every list the same (the projects, a picker's).
pub fn row_highlight(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    r: Rect,
    (selected, hovered): (bool, bool),
) {
    RowHighlight::new(selected, hovered).paint(layer, ctx, r);
}

/// What a row under the mouse is lit with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HoverFill {
    /// The text at this alpha (the usual: [`ROW_HOVER`]).
    Faint(f32),
    /// The theme's `hover_background`.
    Background,
    /// The theme's tree hover (`tree_hover`).
    Tree,
    /// A color of the caller's (a severity's, faint).
    Color(Rgba),
}

/// The usual row highlight's alphas: the chosen one's accent, the hovered one's text, and the
/// chosen one's text while its list doesn't have the keys.
pub const ROW_SELECTED: f32 = 0.10;
pub const ROW_HOVER: f32 = 0.045;
pub const ROW_INACTIVE: f32 = 0.07;

/// A row's highlight, as configured: chosen, under the mouse, its list without the keys
/// (an inactive selection: grey), its corners, its fills. Defaults are [`row_highlight`]'s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowHighlight {
    pub selected: bool,
    pub hovered: bool,
    /// The chosen one's list doesn't have the keys: grey, not the accent.
    pub inactive: bool,
    /// Its corners (logical pixels).
    pub radius: f32,
    pub hover: HoverFill,
    /// The chosen one's accent alpha.
    pub selected_alpha: f32,
    /// The chosen one's own fill (a token: `tree_selection`), over the accent's.
    pub selected_fill: Option<Rgba>,
    /// An outline around the fill, a line wide (a drop target); `None`: none.
    pub outline: Option<Rgba>,
    /// The outline's width (logical pixels); `None`: a line.
    pub outline_width: Option<f32>,
    /// The keys are on it (moved there by them): its edge is the keys' ring — a line wide,
    /// as a row's edge is (never thicker: two edges looked doubled), in the accent as strong
    /// as [`FocusRing::CONTROL`]'s, over any outline of its own; one outline, never a ring
    /// drawn over the row; drawn on a row with no fill too (a group's).
    pub keyed: bool,
}

impl RowHighlight {
    pub fn new(selected: bool, hovered: bool) -> Self {
        Self {
            selected,
            hovered,
            inactive: false,
            radius: radius::MD,
            hover: HoverFill::Faint(ROW_HOVER),
            selected_alpha: ROW_SELECTED,
            selected_fill: None,
            outline: None,
            outline_width: None,
            keyed: false,
        }
    }

    /// The keys are on it (see [`Self::keyed`]'s field).
    pub fn keyed(mut self, keyed: bool) -> Self {
        self.keyed = keyed;
        self
    }

    /// Its list doesn't have the keys.
    pub fn inactive(mut self, inactive: bool) -> Self {
        self.inactive = inactive;
        self
    }

    /// Its corners (logical pixels).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn hover(mut self, hover: HoverFill) -> Self {
        self.hover = hover;
        self
    }

    pub fn selected_alpha(mut self, alpha: f32) -> Self {
        self.selected_alpha = alpha;
        self
    }

    /// The chosen one in `fill` (a token), over the accent's.
    pub fn selected_fill(mut self, fill: Rgba) -> Self {
        self.selected_fill = Some(fill);
        self
    }

    /// Outlined in `color`, a line wide, wherever it's lit.
    pub fn outline(mut self, color: Rgba) -> Self {
        self.outline = Some(color);
        self
    }

    /// Its outline `width` logical pixels wide (on whole pixels, at least a line).
    pub fn outline_width(mut self, width: f32) -> Self {
        self.outline_width = Some(width);
        self
    }

    /// Its fill, if any.
    pub fn fill(&self, p: &Palette) -> Option<Rgba> {
        if self.selected {
            let fill = if self.inactive {
                p.text.with_alpha(ROW_INACTIVE)
            } else {
                self.selected_fill.unwrap_or(p.accent.with_alpha(self.selected_alpha))
            };
            return Some(fill);
        }
        self.hovered.then_some(match self.hover {
            HoverFill::Faint(alpha) => p.text.with_alpha(alpha),
            HoverFill::Background => p.hover_background,
            HoverFill::Tree => p.tree_hover,
            HoverFill::Color(color) => color,
        })
    }

    /// Drawn over `r` (nothing when neither chosen nor hovered).
    pub fn paint(&self, layer: &mut Layer, ctx: &Ctx<'_>, r: Rect) {
        let fill = self.fill(ctx.palette);
        if fill.is_none() && !self.keyed {
            return;
        }
        let fill = fill.map_or(Rgba::TRANSPARENT, |f| ctx.fade(f));
        let quad = Quad::filled(r, fill).rounded(ctx.px(self.radius));
        if self.keyed {
            let color = ctx.fade(ctx.palette.accent.with_alpha(FocusRing::CONTROL.alpha));
            layer.quad(quad.bordered(ctx.line(), color));
            return;
        }
        let width = self.outline_width.map_or(ctx.line(), |w| ctx.px(w).round().max(ctx.line()));
        layer.quad(match self.outline {
            Some(outline) => quad.bordered(width, ctx.fade(outline)),
            None => quad,
        });
    }
}

/// A separator, described fluently and drawn once (a builder): every divider of the design
/// system is one of these — across or down, in the border's color or another, solid or
/// fading.
///
/// ```ignore
/// Divider::across((x0, x1), y).paint((layer, ctx));                  // the border
/// Divider::across((x0, x1), y).card().paint((layer, ctx));           // under a header
/// Divider::down(x, (y0, y1)).fade(Fade::BothEnds).paint((layer, ctx));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Divider {
    /// Across (`true`: horizontal) at `at`, from `span.0` to `span.1`; else down.
    across: bool,
    at: f32,
    span: (f32, f32),
    /// Its color (`None`: the border's).
    color: Option<Rgba>,
    /// The cards' border color (under a panel's header).
    card: bool,
    fade: Fade,
}

/// How a divider fades along its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fade {
    /// Solid all along.
    #[default]
    None,
    /// Its color at its middle, transparent toward both ends (between groups of buttons).
    BothEnds,
    /// Its color at its start (right after what it follows: a caption), transparent toward
    /// its end.
    ToEnd,
}

impl Divider {
    /// Horizontal, at `y`, from `x0` to `x1`.
    pub fn across((x0, x1): (f32, f32), y: f32) -> Self {
        Self { across: true, at: y, span: (x0, x1), color: None, card: false, fade: Fade::None }
    }

    /// Vertical, at `x`, from `y0` to `y1`.
    pub fn down(x: f32, (y0, y1): (f32, f32)) -> Self {
        Self { across: false, ..Self::across((y0, y1), x) }
    }

    /// In `color` (a token: `card_border`, a faded border).
    pub fn color(self, color: Rgba) -> Self {
        Self { color: Some(color), ..self }
    }

    /// In the cards' border color.
    pub fn card(self) -> Self {
        Self { card: true, ..self }
    }

    /// Fading as `fade` says.
    pub fn fade(self, fade: Fade) -> Self {
        Self { fade, ..self }
    }

    /// Drawn into `layer`.
    pub fn paint(self, (layer, ctx): (&mut Layer, &Ctx<'_>)) {
        let base = match (self.color, self.card) {
            (Some(color), _) => color,
            (None, true) => ctx.palette.card_border,
            (None, false) => ctx.palette.border,
        };
        let color = ctx.fade(base);
        let line = ctx.line();
        let (from, to) = self.span;
        // A faded line across sits on a whole pixel (its pieces are whole-pixel runs).
        let at = if self.across && self.fade != Fade::None { self.at.round() } else { self.at };
        let across = self.across;
        let piece = move |start: f32, end: f32| match across {
            true => Rect::new((start, at), (end - start, line)),
            false => Rect::new((at, start), (line, end - start)),
        };
        match self.fade {
            Fade::None => {
                layer.quad(Quad::filled(piece(from, to), color));
            }
            // A short line across gets fewer pieces than one down.
            Fade::BothEnds => {
                let steps = if across { FADED_STEPS / 2 } else { FADED_STEPS };
                faded_line(layer, (from, to - from, steps), (color, arch, piece));
            }
            Fade::ToEnd => {
                faded_line(layer, (from, to - from, FADED_STEPS), (color, |t| 1.0 - t, piece));
            }
        }
    }
}

/// The pieces a faded divider is drawn in.
const FADED_STEPS: usize = 24;

/// A line of `color` along `from..from + len`, drawn in `steps` whole-pixel pieces, each
/// as strong as `strength` says at its middle (0 at its start … 1 at its end): the faded
/// separators' one drawing, no gradient needed from the renderer. `piece` turns a run
/// `(start, end)` into its rectangle.
fn faded_line(
    layer: &mut Layer,
    (from, len, steps): (f32, f32, usize),
    (color, strength, piece): (Rgba, impl Fn(f32) -> f32, impl Fn(f32, f32) -> Rect),
) {
    if len <= 0.0 {
        return;
    }
    let mut start = from.round();
    for i in 0..steps {
        let end = (from + len * (i + 1) as f32 / steps as f32).round();
        if end > start {
            let k = strength((i as f32 + 0.5) / steps as f32);
            layer.quad(Quad::filled(piece(start, end), color.with_alpha(color.a * k * k)));
        }
        start = end;
    }
}

/// From 0 at the ends to 1 at the middle, easing in (a sine's arch).
fn arch(t: f32) -> f32 {
    (std::f32::consts::PI * t).sin()
}

/// What a part of a view draws with into one layer: the layer, the text system, the icons
/// and the design system's context (the theme, the scale). Passed as one to every function
/// drawing a piece of it (a card, a row, a cell, a bar), never as four arguments.
pub struct Pen<'a, 'b> {
    pub layer: &'a mut Layer,
    pub text: &'a mut TextSystem,
    pub icons: &'a icons::Icons,
    pub ds: &'a Ctx<'b>,
}

impl<'b> Pen<'_, 'b> {
    /// Lends it to one part, keeping it usable after.
    pub fn lend(&mut self) -> Pen<'_, 'b> {
        Pen { layer: self.layer, text: self.text, icons: self.icons, ds: self.ds }
    }
}

impl std::fmt::Debug for Pen<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pen").finish_non_exhaustive()
    }
}

/// What a part that makes layers of its own draws with: the scene, the text system, the
/// icons and the design system's context. [`ScenePen::layer`] gives the [`Pen`] of one of its
/// layers.
pub struct ScenePen<'a, 'b> {
    pub scene: &'a mut render_api::Scene,
    pub text: &'a mut TextSystem,
    pub icons: &'a icons::Icons,
    pub ds: &'a Ctx<'b>,
}

impl<'b> ScenePen<'_, 'b> {
    /// Lends it to one part, keeping it usable after.
    pub fn lend(&mut self) -> ScenePen<'_, 'b> {
        ScenePen { scene: self.scene, text: self.text, icons: self.icons, ds: self.ds }
    }

    /// A new layer clipped to `clip` (none: unclipped), and the pen drawing into it.
    pub fn layer(&mut self, clip: Option<kernel::Rect>) -> Pen<'_, 'b> {
        let layer = self.scene.push_layer(clip);
        Pen { layer, text: self.text, icons: self.icons, ds: self.ds }
    }
}

impl std::fmt::Debug for ScenePen<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScenePen").finish_non_exhaustive()
    }
}

#[cfg(test)]
#[path = "../tests/unit/ds.rs"]
mod tests;
