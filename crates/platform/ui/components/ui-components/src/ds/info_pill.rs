//! A pill of information over an area (an image's size and format at its bottom), and a
//! note that passes over it ([`PassingNote`]: "Image saved" holds a moment, fades, and the
//! pill tells its information again). The pill is drawn where it's asked, centered; drawn
//! with a [`PillMotion`] its width glides from one text to the next. The note and the motion
//! keep no clock of their own: they say when their view needs its next frame.

use std::time::{Duration, Instant};

use kernel::anim::{Fade, Tween, look};
use ui_kit::{centered_baseline, draw_text_within};

use super::*;

/// Its height (logical pixels).
const PILL_H: f32 = 28.0;
/// The room on each side of its text (logical pixels).
const PILL_PAD: f32 = 12.0;
/// Its distance from the area's edge (logical pixels).
const PILL_MARGIN: f32 = 14.0;
/// How much smaller than the interface's its text is (logical points).
const PILL_FONT_DELTA: f32 = -1.0;
/// Its ground's alpha: the content under it shows a little.
const PILL_ALPHA: f32 = 0.92;

/// Which edge of its area the pill stands at, centered along it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PillEdge {
    #[default]
    Bottom,
    Top,
}

/// The color of the pill's text: muted (information), plain, or the danger color (a failure).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PillTone {
    #[default]
    Muted,
    Plain,
    Danger,
}

/// A pill of information: its text, where it stands, its tone and how strongly it shows. A
/// builder: `InfoPill::new(text).at(PillEdge::Top).tone(PillTone::Danger)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InfoPill<'a> {
    pub text: &'a str,
    pub edge: PillEdge,
    pub tone: PillTone,
    /// Its distance from the edge (logical pixels).
    pub margin: f32,
    /// How strongly its text shows (0..=1): a passing note fading.
    pub strength: f32,
}

impl<'a> InfoPill<'a> {
    /// `text` at the area's bottom, muted, fully shown.
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            edge: PillEdge::default(),
            tone: PillTone::default(),
            margin: PILL_MARGIN,
            strength: 1.0,
        }
    }

    #[must_use]
    pub fn at(mut self, edge: PillEdge) -> Self {
        self.edge = edge;
        self
    }

    #[must_use]
    pub fn tone(mut self, tone: PillTone) -> Self {
        self.tone = tone;
        self
    }

    /// Its distance from the edge (logical pixels).
    #[must_use]
    pub fn margin(mut self, margin: f32) -> Self {
        self.margin = margin;
        self
    }

    /// How strongly its text shows (clamped to 0..=1).
    #[must_use]
    pub fn strength(mut self, strength: f32) -> Self {
        self.strength = strength.clamp(0.0, 1.0);
        self
    }

    /// What a note says over it at `now` (with how strongly), else itself.
    #[must_use]
    pub fn noted(self, note: &'a PassingNote, now: Instant) -> Self {
        match note.at(now) {
            Some((text, strength)) => {
                let tone = if note.is_failure() { PillTone::Danger } else { self.tone };
                Self { text, tone, strength, ..self }
            }
            None => self,
        }
    }

    fn color(&self, palette: &crate::palette::Palette) -> Rgba {
        let color = match self.tone {
            PillTone::Muted => palette.text_muted,
            PillTone::Plain => palette.text,
            PillTone::Danger => palette.danger,
        };
        color.with_alpha(color.a * self.strength)
    }
}

/// `pill` drawn in `area`, centered along its edge. Returns where (empty text: nothing, an
/// empty rect).
pub fn info_pill(pen: &mut Pen<'_, '_>, area: Rect, pill: &InfoPill<'_>) -> Rect {
    paint_pill(pen, (area, pill), None)
}

/// `pill` drawn as [`info_pill`] does, moving as its text changes (`motion`, kept by the
/// view): its width glides to the new text's, the new text appearing. Returns where.
pub fn info_pill_moving(
    pen: &mut Pen<'_, '_>,
    (area, pill): (Rect, &InfoPill<'_>),
    motion: &mut PillMotion,
) -> Rect {
    let at = paint_pill(pen, (area, pill), Some(&mut *motion));
    // Gliding to a new text: it asks for its own frames while it's drawn.
    if motion.animating() {
        pen.layer.want_frame(kernel::time::now(), "info-pill");
    }
    at
}

fn paint_pill(
    pen: &mut Pen<'_, '_>,
    (area, pill): (Rect, &InfoPill<'_>),
    motion: Option<&mut PillMotion>,
) -> Rect {
    if pill.text.is_empty() {
        return Rect::default();
    }
    let Pen { layer, text, ds: ctx, .. } = pen.lend();
    let font = ctx.ui_font(PILL_FONT_DELTA);
    let metrics = text.metrics(&font);
    let shaped = text.shape_line(pill.text, &font);
    let pad = ctx.px(PILL_PAD);
    let wanted = (shaped.width + pad * 2.0).round();
    let (w, appear) = match motion {
        Some(motion) => motion.follow((pill.text, wanted), ctx.scale),
        None => (wanted, 1.0),
    };
    let w = w.round();
    let h = ctx.px(PILL_H);
    let x = (area.min_x() + (area.size.width - w) / 2.0).round();
    let y = match pill.edge {
        PillEdge::Bottom => area.max_y() - h - ctx.px(pill.margin),
        PillEdge::Top => area.min_y() + ctx.px(pill.margin),
    };
    let rect = Rect::new((x, y), (w, h));
    let palette = ctx.palette;
    let color = pill.color(palette);
    let color = color.with_alpha(color.a * appear);
    ui_kit::access::group(
        || ui_kit::access::Described::new(ui_kit::access::Role::Label, pill.text, rect),
        || {
            layer.quad(
                Quad::filled(rect, palette.popup_background.with_alpha(PILL_ALPHA))
                    .rounded(h / 2.0)
                    .bordered(ctx.line(), palette.popup_border),
            );
            let baseline = centered_baseline(rect.min_y(), h, &metrics);
            // Centered in the pill, what's past its inside not drawn (while it grows).
            let left = (rect.center().x - shaped.width / 2.0).round();
            let inside = (rect.min_x() + pad / 2.0, rect.max_x() - pad / 2.0);
            draw_text_within(layer, (&shaped, (left, baseline)), (color, inside));
        },
    );
    rect
}

/// How a pill moves as its text changes ([`info_pill_moving`]): its width gliding to the new
/// text's (`look::LAYOUT`), the new text appearing (`look::FADE`). Kept by the view; its
/// view says it's animating while it moves ([`Self::animating`]). The first text is shown as
/// it is; a new scale is taken at once (never a glide from the old pixels).
#[derive(Debug, Clone, Default)]
pub struct PillMotion {
    /// The text it last showed, at what scale.
    shown: Option<(String, f32)>,
    /// Its width (physical pixels).
    width: Option<Tween>,
    /// How strongly its text shows (0..=1), rising after a change.
    appear: Option<Tween>,
}

impl PillMotion {
    /// It moves now (its view's `moving`).
    pub fn animating(&self) -> bool {
        self.width.is_some_and(|t| t.animating()) || self.appear.is_some_and(|t| t.animating())
    }

    /// Its width and its text's strength now, for `text` wanting `wanted` (physical pixels)
    /// at `scale`.
    fn follow(&mut self, (text, wanted): (&str, f32), scale: f32) -> (f32, f32) {
        let same_scale =
            self.shown.as_ref().is_some_and(|(_, s)| (*s - scale).abs() < f32::EPSILON);
        let changed = self.shown.as_ref().is_none_or(|(t, _)| t != text);
        match (&mut self.width, same_scale) {
            (Some(width), true) => {
                width.retarget(wanted);
            }
            _ => {
                let layout = look::LAYOUT;
                self.width = Some(Tween::new(wanted, layout.time).ease(layout.ease));
                self.appear = None;
            }
        }
        if changed {
            // A text after another appears; the first one is shown as it is.
            if self.shown.is_some() && same_scale {
                let fade = look::FADE;
                let mut appear = Tween::new(0.0, fade.time).ease(fade.ease);
                appear.retarget(1.0);
                self.appear = Some(appear);
            }
            self.shown = Some((text.to_owned(), scale));
        } else if !same_scale {
            self.shown = Some((text.to_owned(), scale));
        }
        let width = self.width.map_or(wanted, |t| t.value());
        (width, self.appear.map_or(1.0, |t| t.value()))
    }
}

/// How long a passing note holds before it fades, unless told otherwise.
pub const NOTE_HOLD: Duration = Duration::from_millis(2500);

/// A note shown over a pill: one that passes (it holds, fades, and the pill tells its own
/// text again) or one that stays (a failure the user should read) until it's cleared or
/// another replaces it. Its view says it's animating while it fades ([`Self::animating`]:
/// frames at the animations' pace) and wakes at the end of its hold and of its fade
/// ([`Self::next_frame`]); nothing in between, nothing once it's gone.
#[derive(Debug, Clone, Default)]
pub struct PassingNote {
    /// What it says, and how it goes (`None`: it stays): its fade and when its hold ends.
    shown: Option<(String, Option<(Fade, Instant)>)>,
    /// It tells a failure (the danger color).
    failure: bool,
    /// How long a passing one holds (`None`: [`NOTE_HOLD`]).
    hold: Option<Duration>,
}

impl PassingNote {
    /// Its passing notes held `hold` before they fade.
    #[must_use]
    pub fn holding(mut self, hold: Duration) -> Self {
        self.hold = Some(hold);
        self
    }

    /// `text` shown from `now`, then gone.
    pub fn pass(&mut self, text: impl Into<String>, now: Instant) {
        let hold = self.hold.unwrap_or(NOTE_HOLD);
        let mut fade = Fade::new(look::FADE.time, hold, look::FADE.time);
        fade.touch(now);
        self.shown = Some((text.into(), Some((fade, now + hold))));
        self.failure = false;
    }

    /// `text` shown until it's cleared or replaced.
    pub fn stay(&mut self, text: impl Into<String>) {
        self.shown = Some((text.into(), None));
        self.failure = false;
    }

    /// A failure shown until it's cleared or replaced, in the danger color.
    pub fn fail(&mut self, text: impl Into<String>) {
        self.stay(text);
        self.failure = true;
    }

    pub fn clear(&mut self) {
        self.shown = None;
        self.failure = false;
    }

    /// It tells a failure.
    pub fn is_failure(&self) -> bool {
        self.failure && self.shown.is_some()
    }

    /// What it says at `now` and how strongly (`None`: nothing, or passed).
    pub fn at(&self, now: Instant) -> Option<(&str, f32)> {
        let (text, passes) = self.shown.as_ref()?;
        let Some((fade, _)) = passes else { return Some((text, 1.0)) };
        let strength = fade.value(now, false);
        // Appearing it starts from nothing: gone only once it has faded out.
        (strength > 0.0 || fade.fading_in(now)).then_some((text.as_str(), strength))
    }

    /// It fades in or out at `now` (its view's `moving`).
    pub fn animating(&self, now: Instant) -> bool {
        let Some((_, Some((fade, _)))) = &self.shown else { return false };
        fade.animating(now, false)
    }

    /// When its view should wake (its `Frames::at`): the end of its hold, then the end of
    /// its fade (the frame where the pill tells its own text again); `None` while it stays,
    /// or once it's gone.
    pub fn next_frame(&self, now: Instant) -> Option<Instant> {
        let Some((_, Some((_, held)))) = &self.shown else { return None };
        let fade_out = if kernel::anim::still() { Duration::ZERO } else { look::FADE.time };
        [*held, *held + fade_out].into_iter().find(|at| now < *at)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ds/info_pill.rs"]
mod tests;
