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
    /// A sign on its bottom-right corner: what the named thing is (a remote project's kind).
    pub mark: Option<AvatarMark>,
}

/// A sign on an avatar's corner: an icon of the set in a small round, in the accent (white
/// icon: a kind of its own) or quiet (a plain one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AvatarMark {
    pub icon: &'static str,
    pub accent: bool,
}

/// A corner sign's round, how far it reaches past the avatar's corner, and the room around
/// its icon (logical pixels).
const MARK_SIZE: f32 = 15.0;
const MARK_OUT: f32 = 6.0;
const MARK_ICON_ROOM: f32 = 5.0;

/// A tinted avatar's fill (its color's alpha), and its letters' font (below the UI's).
pub(super) const AVATAR_TINT: f32 = 0.16;

pub(super) const AVATAR_FONT: f32 = -4.0;

/// A solid avatar's corners (logical pixels), and its letters' share of its height.
pub(super) const AVATAR_RADIUS: f32 = 5.0;

pub(super) const AVATAR_LETTERS: f32 = 0.5;

impl<'a> Avatar<'a> {
    /// `name`'s avatar in `color`, tinted.
    pub fn new(name: &'a str, color: Rgba) -> Self {
        Self { name, color, look: AvatarLook::Tinted, mark: None }
    }

    /// A sign on its corner (see [`AvatarMark`]).
    pub fn mark(mut self, mark: Option<AvatarMark>) -> Self {
        self.mark = mark;
        self
    }

    /// A rounded square filled with its color, white bold letters.
    pub fn solid(mut self) -> Self {
        self.look = AvatarLook::Solid;
        self
    }

    /// Drawn in `rect` (square).
    pub fn paint(&self, pen: &mut Pen<'_, '_>, rect: Rect) {
        let (icons, ctx) = (pen.icons, pen.ds);
        let side = rect.size.height;
        let (font, letters) = match self.look {
            AvatarLook::Tinted => {
                let back = Quad::filled(rect, ctx.fade(self.color.with_alpha(AVATAR_TINT)));
                pen.layer.quad(back.rounded(side / 2.0));
                (ctx.ui_font(AVATAR_FONT).with_weight(Font::SEMIBOLD), self.color)
            }
            AvatarLook::Solid => {
                let back = Quad::filled(rect, ctx.fade(self.color));
                pen.layer.quad(back.rounded(ctx.px(AVATAR_RADIUS).round()));
                let size = (side * AVATAR_LETTERS).round();
                (Font::new(ctx.palette.ui_font.clone(), size).with_weight(Font::BOLD), Rgba::WHITE)
            }
        };
        let shaped = pen.text.shape_line(Initials::of(self.name).as_str(), &font);
        let baseline = match self.look {
            AvatarLook::Tinted => optical_baseline(rect.min_y(), side, &font),
            AvatarLook::Solid => {
                ui_kit::centered_baseline(rect.min_y(), side, &pen.text.metrics(&font))
            }
        };
        let x = (rect.min_x() + (rect.size.width - shaped.width) / 2.0).round();
        // Initials are a picture of the name, not text to read (the name is said beside it).
        ui_kit::access::silent(|| {
            draw_text(pen.layer, (&shaped, (x, baseline), ctx.fade(letters)))
        });
        if let Some(mark) = self.mark {
            paint_mark((pen.layer, icons, ctx), rect, mark);
        }
    }
}

/// `mark` on `avatar`'s bottom-right corner, ringed in the ground it stands on.
fn paint_mark(
    (layer, icons, ctx): (&mut Layer, &icons::Icons, &Ctx<'_>),
    avatar: Rect,
    mark: AvatarMark,
) {
    let p = ctx.palette;
    let (size, out) = (ctx.px(MARK_SIZE), ctx.px(MARK_OUT));
    let corner =
        Rect::new((avatar.max_x() - size + out, avatar.max_y() - size + out), (size, size));
    let fill = if mark.accent { p.accent } else { p.popup_background };
    layer.quad(
        Quad::filled(corner, ctx.fade(fill))
            .rounded(size / 2.0)
            .bordered(ctx.line(), ctx.fade(p.popup_background)),
    );
    let Some(id) = icons.id(mark.icon) else { return };
    let s = size - ctx.px(MARK_ICON_ROOM);
    let at =
        Rect::new((corner.min_x() + (size - s) / 2.0, corner.min_y() + (size - s) / 2.0), (s, s));
    let color = if mark.accent { Rgba::WHITE } else { p.text_muted };
    ui_kit::draw_icon((layer, icons), (id, at, ctx.fade(color)));
}
