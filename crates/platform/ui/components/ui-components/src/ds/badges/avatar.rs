//! A name's avatar: its initials on a tinted round or a solid square.

use super::*;

/// How an [`Avatar`] looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarLook {
    /// A circle faintly in its color, the initials in it (a picker's row).
    #[default]
    Tinted,
    /// A rounded square filled with its color, the initials in white, bold (a project's).
    Solid,
}

/// A name's avatar: its initials ([`initials`]) on its color, in a square rect. The one
/// avatar of the app: a picker's rows, the projects, the top bar's project (a button's
/// [`super::ButtonSpec::avatar`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Avatar<'a> {
    pub name: &'a str,
    pub color: Rgba,
    pub look: AvatarLook,
}

/// A tinted avatar's fill (its color's alpha), and its letters' font (below the UI's).
pub(super) const AVATAR_TINT: f32 = 0.16;

pub(super) const AVATAR_FONT: f32 = -4.0;

/// A solid avatar's corners (logical pixels), and its letters' share of its height.
pub(super) const AVATAR_RADIUS: f32 = 5.0;

pub(super) const AVATAR_LETTERS: f32 = 0.5;

impl<'a> Avatar<'a> {
    /// `name`'s avatar in `color`, tinted.
    pub fn new(name: &'a str, color: Rgba) -> Self {
        Self { name, color, look: AvatarLook::Tinted }
    }

    /// A rounded square filled with its color, white bold letters.
    pub fn solid(mut self) -> Self {
        self.look = AvatarLook::Solid;
        self
    }

    /// Drawn in `rect` (square).
    pub fn paint(&self, pen: &mut Pen<'_, '_>, rect: Rect) {
        let Pen { layer, text, ds: ctx, .. } = pen.lend();
        let side = rect.size.height;
        let (font, letters) = match self.look {
            AvatarLook::Tinted => {
                let back = Quad::filled(rect, ctx.fade(self.color.with_alpha(AVATAR_TINT)));
                layer.quad(back.rounded(side / 2.0));
                (ctx.ui_font(AVATAR_FONT).with_weight(Font::SEMIBOLD), self.color)
            }
            AvatarLook::Solid => {
                let back = Quad::filled(rect, ctx.fade(self.color));
                layer.quad(back.rounded(ctx.px(AVATAR_RADIUS).round()));
                let size = (side * AVATAR_LETTERS).round();
                (Font::new(ctx.palette.ui_font.clone(), size).with_weight(Font::BOLD), Rgba::WHITE)
            }
        };
        let shaped = text.shape_line(Initials::of(self.name).as_str(), &font);
        let baseline = match self.look {
            AvatarLook::Tinted => optical_baseline(rect.min_y(), side, &font),
            AvatarLook::Solid => {
                ui_kit::centered_baseline(rect.min_y(), side, &text.metrics(&font))
            }
        };
        let x = (rect.min_x() + (rect.size.width - shaped.width) / 2.0).round();
        // Initials are a picture of the name, not text to read (the name is said beside it).
        ui_kit::access::silent(|| draw_text(layer, (&shaped, (x, baseline), ctx.fade(letters))));
    }
}
