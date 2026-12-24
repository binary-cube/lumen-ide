//! The startup screen: a wide card with the app illustration as background, the app's name
//! written large and widely spaced over it, the version, the status and an animated progress
//! bar on the bottom edge.
//!
//! The illustration comes from the app (a texture decoded once); without it, the card stays
//! a dark gradient background. The app decides how long it is shown and gives it the
//! animation phase and the opacity.

use crate::ds::space;
use kernel::{Rect, Rgba};
use render_api::{ImageData, ImageInstance, Quad};
use text_layout::Font;
use ui_kit::draw_text;

use crate::Painter;

/// The cyan the loading bar's glow leans to from the accent.
const GLOW: Rgba = Rgba::rgb(0x22d3ee);
/// The splash's card (logical pixels): its inset, the room it keeps from the window's edges,
/// its least width; the name's wordmark (its size, its letters' tracking); the status line's
/// font and its ink (of white); the progress track (its height, above the bottom).
const SPLASH_PAD: f32 = 30.0;
const VIEW_MARGIN: f32 = 48.0;
const CARD_MIN_W: f32 = 200.0;
const WORDMARK_SIZE: f32 = 40.0;
const WORDMARK_TRACKING: f32 = 12.0;
const STATUS_FONT: f32 = 13.0;
const STATUS_INK: f32 = 0.70;
const TRACK_H: f32 = 3.0;
const TRACK_BOTTOM: f32 = 10.0;

#[derive(Debug, Default)]
pub struct Splash;

/// Where and how the splash is painted: its area, the scale, the bar's phase, the opacity.
#[derive(Debug, Clone, Copy)]
pub struct SplashFrame {
    pub bounds: Rect,
    pub scale: f32,
    pub phase: f32,
    pub opacity: f32,
}

impl Splash {
    /// The card width (logical pixels) and its corner radius: the app prepares the
    /// illustration for them (cropped to the card's aspect ratio, corners rounded in pixels).
    pub const WIDTH: f32 = 600.0;
    pub const RADIUS: f32 = 12.0;
    /// The bar's piece: its share of the track and its passes a second of `phase`.
    const BAR_SHARE: f32 = 0.22;
    const BAR_PACE: f32 = 0.7;
    /// The card's aspect ratio (width / height).
    pub const ASPECT: f32 = 1.45;
}

impl Splash {
    /// `phase` grows continuously over time (seconds) and animates the bar; `opacity` ∈ [0, 1]
    /// fades the whole screen at the end.
    pub fn paint(
        &self,
        frame: SplashFrame,
        (version, status, art): (&str, &str, Option<&ImageData>),
        painter: Painter<'_>,
    ) {
        let SplashFrame { bounds, scale, phase, opacity } = frame;
        let Painter { text, scene, palette, icons } = painter;
        let px = |v: f32| (v * scale).round();
        let fade = |c: Rgba| c.with_alpha(c.a * opacity);
        scene.push_layer(Some(bounds)).quad(Quad::filled(bounds, fade(palette.window_background)));
        let (card, chip) = Self::paint_card(
            (bounds, (scale, opacity)),
            (version, art),
            Painter { text, scene, palette, icons },
        );
        let layer = scene.push_layer(Some(bounds));
        let pad = px(SPLASH_PAD);
        let small = Font::new(palette.ui_font.clone(), px(STATUS_FONT));
        let chip_h = chip.size.height;
        let radius = px(Self::RADIUS);

        // The status, in the bottom right.
        let shaped = text.shape_line(status, &small);
        draw_text(
            layer,
            (
                &shaped,
                (
                    (card.max_x() - pad - shaped.width).round(),
                    (chip.min_y() + (chip_h + small.size * 0.72) / 2.0).round(),
                ),
                fade(Rgba::WHITE.with_alpha(STATUS_INK)),
            ),
        );

        // Indeterminate progress bar on the card's bottom edge: a bright segment
        // that travels from left to right.
        let track_h = px(TRACK_H);
        let inset = radius;
        let track = Rect::new(
            (card.min_x() + inset, card.max_y() - track_h - px(TRACK_BOTTOM)),
            (card.size.width - 2.0 * inset, track_h),
        );
        // The piece glides across once every 1/0.7 s, a share of the track wide.
        let ds = crate::ds::Ctx::new(palette, scale).with_opacity(opacity);
        let glow = palette.accent.mix(GLOW, 0.35);
        crate::ds::ProgressBar::unknown()
            .on_dark()
            .color(glow)
            .min_fill(0.0)
            .glide(Self::BAR_SHARE)
            .sweep_at((phase * Self::BAR_PACE).fract())
            .paint_bar(layer, &ds, track);
    }

    /// The shared card (splash and "About"): the shadow, the illustration, the name and the
    /// version. Returns the card and the version pill (so the rest can align with them).
    pub(crate) fn paint_card(
        (bounds, (scale, opacity)): (Rect, (f32, f32)),
        (version, art): (&str, Option<&ImageData>),
        painter: Painter<'_>,
    ) -> (Rect, Rect) {
        let Painter { text, scene, palette, .. } = painter;
        let px = |v: f32| (v * scale).round();
        let fade = |c: Rgba| c.with_alpha(c.a * opacity);
        let layer = scene.push_layer(Some(bounds));
        // The card: the illustration's proportions (≈ 2.5 : 1), as large as fits.
        let aspect = art.map_or(Self::ASPECT, |a| a.width as f32 / a.height.max(1) as f32);
        let card_w = px(Self::WIDTH).min(bounds.size.width - px(VIEW_MARGIN)).max(px(CARD_MIN_W));
        let card_h = (card_w / aspect).min(bounds.size.height - px(VIEW_MARGIN)).round();
        let card = Rect::new(
            (
                (bounds.min_x() + (bounds.size.width - card_w) / 2.0).round(),
                (bounds.min_y() + (bounds.size.height - card_h) / 2.0).round(),
            ),
            (card_w, card_h),
        );
        let radius = px(Self::RADIUS);
        // Soft, wide shadow (many nearly transparent layers), with no visible edge.
        crate::ds::soft_shadow(layer, (card, radius), (scale, opacity));
        layer.quad(Quad::filled(card, fade(crate::ds::NIGHT)).rounded(radius));

        // The illustration, over the whole card.
        if let Some(art) = art {
            let images = scene.push_layer(Some(card));
            images.images.push(ImageInstance::new(art.clone(), card, opacity));
        }

        let layer = scene.push_layer(Some(bounds));
        // (The bottom gradient, for text readability, is already in the illustration.)
        // The app's name (`brand.toml`): capitals, large, widely letter-spaced, white;
        // below it, the version.
        let pad = px(SPLASH_PAD);
        let baseline = card.max_y() - pad - px(WORDMARK_SIZE);
        let mark = crate::ds::Wordmark {
            family: &palette.ui_font,
            size: px(WORDMARK_SIZE),
            tracking: px(WORDMARK_TRACKING),
            accent: palette.accent,
            opacity,
        };
        crate::ds::wordmark(
            (layer, text),
            (&mark, kernel::brand::NAME),
            (card.min_x() + pad, baseline),
        );
        let chip = crate::ds::version_pill(
            (layer, text),
            (&palette.ui_font, version),
            ((card.min_x() + pad, baseline + px(space::LG)), (scale, opacity)),
        );

        (card, chip)
    }
}

#[cfg(test)]
#[path = "../tests/unit/splash.rs"]
mod tests;
