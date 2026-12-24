//! The app modal: the common frame for windows over the app (settings, lists,
//! forms). Configurable via [`ModalSpec`]: the size, the header (title, subtitle,
//! closing with the `esc` key, a field beside it), side navigation by sections (optional:
//! grouped under captions, as tabs when the window is narrow), the key footer (optional). Draws the dimmed backdrop, the surface, the header, the sections and
//! the footer, then returns the content area, where the caller draws.
//!
//! Interaction: [`Modal::hit`] tells what is under the mouse (close, a section, the content,
//! or outside: nothing — a modal never closes on a click outside), [`Modal::hover`] holds the hover state, and ↑ / ↓ move
//! the active section ([`Modal::step_section`]).

mod paint;
use crate::ds::space;
pub use paint::ModalShown;
use ui_components::ds::{Pen, ScenePen};

use kernel::{Point, Rect};
use render_api::{Layer, Quad, Scene};
use text_layout::Font;
use ui_kit::{KeyHint, draw_icon, draw_text};

use crate::anim::Appear;
use crate::ds::{self, Ctx, Elevation, radius};
use crate::palette::Palette;
use ui_components::form::NavItem;

/// The modal's size (maximum width × height, in logical pixels).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalSize {
    Small,
    Medium,
    Large,
    /// The settings: a navigation of many pages beside wide content.
    XLarge,
}

impl ModalSize {
    fn logical(self) -> (f32, f32) {
        match self {
            Self::Small => (460.0, 360.0),
            Self::Medium => (680.0, 520.0),
            Self::Large => (880.0, 620.0),
            Self::XLarge => (920.0, 720.0),
        }
    }
}

/// A section in the side navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModalSection<'a> {
    pub id: &'static str,
    pub label: &'a str,
    /// The icon name (from the app's set).
    pub icon: &'static str,
    /// The caption of the group it's in (shown over the group's first section; consecutive
    /// sections with the same caption are one group; empty: none) and the group's icon
    /// (its tab when narrow).
    pub group: &'a str,
    pub group_icon: &'static str,
}

/// The extra room above a group's caption, but the first's (logical pixels).
const NAV_GROUP_GAP: f32 = 8.0;

/// Narrower than this (logical pixels), a grouped navigation becomes tabs over the content
/// (its groups, then the chosen group's sections); also when its list wouldn't fit.
pub const NAV_TABS_BELOW: f32 = 760.0;
/// A section's row in the side navigation (logical pixels).
const NAV_ROW: f32 = 28.0;
/// A status line's icon (logical pixels).
const STATUS_ICON: f32 = 15.0;

/// A modal's configuration.
#[derive(Debug, Clone, Copy)]
pub struct ModalSpec<'a> {
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    /// An icon before the title, on an accent tile (the icon's name, from the app's set).
    pub icon: Option<&'static str>,
    pub size: ModalSize,
    /// The side navigation (empty: none).
    pub sections: &'a [ModalSection<'a>],
    /// Space reserved at the top of the navigation (logical pixels), e.g. for a search field.
    pub nav_header: f32,
    /// Room for a field in the header, left of `esc` (logical pixels wide; 0: none): see
    /// [`Modal::header_field`].
    pub header_field: f32,
    pub active: Option<&'static str>,
    /// The key footer (empty: no footer).
    pub hints: &'a [KeyHint<'a>],
    /// The footer's buttons, right of the keys (the first the rightmost): the footer is then
    /// as tall as a form's ([`ds::MODAL_FOOTER_H`]); a click on one is
    /// [`ModalHit::Button`].
    pub buttons: &'a [ui_components::ModalButton],
    /// What the footer says instead of the keys (something running, a question).
    pub status: Option<&'a ui_components::ModalStatus>,
    /// The content's own height (logical pixels), when it asks for one: the window then as
    /// tall as its header, that and its footer — never taller than its size. `None`: the
    /// size's height.
    pub fit: Option<f32>,
    /// The narrowest the content reads at (logical pixels), when it's a short one (a
    /// question): the window then as wide as that or as its title needs, never wider than its
    /// size. `None`: the size's width.
    pub fit_width: Option<f32>,
    /// With `fit_width`: whether a long title widens the window (a question's does); `false`
    /// keeps it as wide as asked, its title cut with `…`.
    pub title_widens: bool,
    /// The content's zoom (1 = 100%), when it has one: `− 100% +` on the footer's right.
    pub zoom: Option<f32>,
    /// It can be closed from its header (`esc`, clickable); `false`: no `esc` drawn and
    /// nothing there to click (work under way that mustn't be left).
    pub closable: bool,
}

/// What is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalHit {
    Close,
    Section(&'static str),
    Content,
    /// A footer's button (its index in [`ModalSpec::buttons`]).
    Button(usize),
    /// The footer's zoom: out, back to 100%, in.
    Zoom(ZoomStep),
}

/// A step of the footer's zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomStep {
    Out,
    Reset,
    In,
}

/// Where a footer's status line goes and how it looks.
struct StatusLine<'a> {
    /// The room left of the buttons (the footer's height).
    area: Rect,
    mid: f32,
    icon: Option<&'a str>,
    color: kernel::Rgba,
}

/// A footer's status: its icon, its text cut to the room. Returns where it was cut short
/// and all of it (its tooltip).
fn status_line(
    pen: &mut Pen<'_, '_>,
    at: StatusLine<'_>,
    (what, font): (&str, &Font),
) -> Option<(Rect, String)> {
    let (icons, ctx) = (pen.icons, pen.ds);
    let StatusLine { area, mid, icon, color } = at;
    let mut x = area.min_x();
    if let Some(id) = icon.and_then(|name| icons.id(name)) {
        let s = ctx.px(STATUS_ICON);
        draw_icon(
            (pen.layer, icons),
            (id, Rect::new((x, (mid - s / 2.0).round()), (s, s)), ctx.fade(color)),
        );
        x += s + ctx.px(space::SM);
    }
    let shown = ds::ellipsize(pen.text, (what, font), (area.max_x() - x).max(0.0));
    let shaped = pen.text.shape_line(&shown, font);
    let base = ds::optical_baseline(area.min_y(), area.size.height, font);
    draw_text(pen.layer, (&shaped, (x, base), ctx.fade(color)));
    (shown != what).then(|| (area, what.to_owned()))
}

#[derive(Debug, Default)]
pub struct Modal {
    open: bool,
    viewport: Rect,
    scale: f32,
    panel: Rect,
    close: Rect,
    content: Rect,
    sections: Vec<(Rect, &'static str)>,
    nav: Rect,
    /// The header's field (from the last paint; empty without one).
    header_field: Rect,
    hover: Option<ModalHit>,
    appear: Appear,
    /// The side navigation taller than its room scrolls (as the projects list does), with
    /// its bar.
    nav_scroll: ui_components::ScrollState,
    nav_overflows: bool,
    nav_bar: ui_components::EdgeScrollbar,
    /// Where each section's row stands in the navigation, from its content's top (its top,
    /// its height; a group's first row from the group's caption; from the last paint: the
    /// layout doesn't move with the scroll).
    nav_rows: Vec<(&'static str, f32, f32)>,
    /// The active section the navigation was last scrolled to show: another one (↑ ↓, a
    /// page shown from elsewhere) is brought into view at the next paint.
    nav_revealed: Option<&'static str>,
    /// The footer's buttons (from the last paint).
    buttons: Vec<Rect>,
    /// The footer's status where it was cut short, and all of it (its tooltip).
    status_tip: Option<(Rect, String)>,
    /// The footer's zoom steps (from the last paint).
    zoom: Vec<(Rect, ZoomStep)>,
}

impl Modal {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
        self.hover = None;
        // Its active section shown again, wherever the list was left.
        self.nav_revealed = None;
        self.appear.start(kernel::anim::look::APPEAR.time);
    }

    pub fn close(&mut self) {
        self.open = false;
        self.hover = None;
    }

    pub fn set_viewport(&mut self, viewport: Rect, scale: f32) {
        self.viewport = viewport;
        self.scale = scale;
    }

    /// Appearing (only while open: closed, it's gone at once and moves for nobody).
    pub fn moving(&self) -> bool {
        self.is_open() && self.appear.animating()
    }

    /// The side navigation (from the last paint; empty without sections).
    pub fn nav(&self) -> Rect {
        self.nav
    }

    /// Whether `p` is over the side navigation: the wheel there is the navigation's, even
    /// at its end (it never moves the content instead).
    pub fn over_nav(&self, p: Point) -> bool {
        self.nav.size.width > 0.0 && self.nav.contains(p)
    }

    /// The side navigation scrolled by `dy` when `p` is over it and it's taller than its
    /// room. `true` if it scrolled.
    pub fn scroll_nav(&mut self, p: Point, dy: f32) -> bool {
        if !self.nav_overflows || !self.nav.contains(p) {
            return false;
        }
        self.nav_scroll.scroll_by(dy)
    }

    /// How far the side navigation is scrolled (physical pixels).
    pub fn nav_scroll(&self) -> f32 {
        self.nav_scroll.offset()
    }

    /// A press on the navigation's scrollbar: `true` if it took it.
    pub fn press_nav_bar(&mut self, p: Point) -> bool {
        if !self.nav_overflows {
            return false;
        }
        match self.nav_bar.press(p) {
            Some(offset) => {
                self.nav_scroll.scroll_to(offset);
                true
            }
            None => false,
        }
    }

    /// The navigation's scrollbar dragged to `p`: `true` if it moved.
    pub fn drag_nav_bar(&mut self, p: Point) -> bool {
        match self.nav_bar.drag(p) {
            Some(offset) => self.nav_scroll.scroll_to(offset),
            None => false,
        }
    }

    /// The navigation's scrollbar is dragged.
    pub fn nav_bar_held(&self) -> bool {
        self.nav_bar.is_dragging()
    }

    /// The mouse released: `true` if the navigation's scrollbar was held.
    pub fn release_nav_bar(&mut self) -> bool {
        self.nav_bar.release()
    }

    /// Its navigation bar as a control (`ui_components::control`).
    pub fn nav_grab(&mut self) -> NavGrab<'_> {
        NavGrab(self)
    }

    /// The header's field, left of `esc` (from the last paint; empty without one).
    pub fn header_field(&self) -> Rect {
        self.header_field
    }

    /// The content area (from the last paint).
    pub fn content(&self) -> Rect {
        self.content
    }

    /// What is at point `p`. A click outside the panel does nothing: the modal closes
    /// only with × or Esc.
    /// The footer's status under `p` when it was cut short: all of it (a tooltip).
    pub fn status_tip(&self, p: Point) -> Option<(Rect, String)> {
        self.status_tip.as_ref().filter(|(r, _)| r.contains(p)).cloned()
    }

    pub fn hit(&self, p: Point) -> Option<ModalHit> {
        if !self.open || !self.panel.contains(p) {
            return None;
        }
        if self.close.contains(p) {
            return Some(ModalHit::Close);
        }
        if let Some(i) = self.buttons.iter().position(|r| r.contains(p)) {
            return Some(ModalHit::Button(i));
        }
        if let Some((_, step)) = self.zoom.iter().find(|(r, _)| r.contains(p)) {
            return Some(ModalHit::Zoom(*step));
        }
        if let Some((_, id)) = self.sections.iter().find(|(r, _)| r.contains(p)) {
            return Some(ModalHit::Section(id));
        }
        self.content.contains(p).then_some(ModalHit::Content)
    }

    /// `true` if the item under the mouse changed (close / section).
    pub fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p).filter(|h| *h != ModalHit::Content && (self.panel.contains(p)));
        let changed = hover != self.hover;
        self.hover = hover;
        let bar = self.nav_overflows && self.nav_bar.hover(p);
        changed || bar
    }

    /// The section next to the active one (↑ / ↓), if any.
    pub fn step_section(
        &self,
        sections: &[ModalSection<'_>],
        active: &str,
        delta: isize,
    ) -> Option<&'static str> {
        let i = sections.iter().position(|s| s.id == active)? as isize;
        let next = ui_kit::step_index(i as usize, delta, sections.len());
        Some(sections[next].id)
    }

    /// The modal to a screen reader, while the guard lives (held over its frame and its
    /// content): a dialog named by its title, what's behind it not read meanwhile.
    pub fn told(&self, spec: &ModalSpec<'_>) -> Option<ui_kit::access::Opened> {
        if !self.open {
            return None;
        }
        ui_kit::access::open(|| {
            ui_kit::access::Described::new(ui_kit::access::Role::Dialog, spec.title, self.viewport)
        })
    }
}

/// Consecutive sections with the same group caption.
struct GroupRun<'a> {
    caption: &'a str,
    icon: &'static str,
    range: std::ops::Range<usize>,
}

fn group_runs<'a>(sections: &[ModalSection<'a>]) -> Vec<GroupRun<'a>> {
    let mut out: Vec<GroupRun<'a>> = Vec::new();
    for (i, s) in sections.iter().enumerate() {
        match out.last_mut() {
            Some(run) if run.caption == s.group => run.range.end = i + 1,
            _ => out.push(GroupRun { caption: s.group, icon: s.group_icon, range: i..i + 1 }),
        }
    }
    out
}

/// A key footer's place: the bottom `height` of `panel` (its corners `radius`, logical),
/// its hints from `pad` in.
#[derive(Debug, Clone, Copy)]
pub(crate) struct KeyFooter {
    pub panel: Rect,
    pub height: f32,
    pub pad: f32,
    pub radius: f32,
}

/// The list windows' key footer (the modals', the menu drawer's): a faint strip at the
/// bottom of the panel, clipped to its rounded shape, a divider over it and the hints on it
/// (at most `width` wide).
pub(crate) fn paint_key_footer(
    pen: &mut ScenePen<'_, '_>,
    (footer, width): (KeyFooter, f32),
    hints: &[KeyHint<'_>],
) {
    let ctx = pen.ds;
    let (p, footer_h) = (footer.panel, footer.height);
    let foot = Rect::new((p.min_x(), p.max_y() - footer_h), (p.size.width, footer_h));
    let fl = pen.scene.push_layer(Some(foot));
    let inset = ctx.line();
    let shape = Rect::new(
        (p.min_x() + inset, p.min_y()),
        (p.size.width - 2.0 * inset, p.size.height - inset),
    );
    fl.quad(
        Quad::filled(shape, ctx.fade(ctx.palette.text.with_alpha(ds::BAND_TINT)))
            .rounded((ctx.px(footer.radius) - inset).max(0.0)),
    );
    let fl = pen.scene.push_layer(Some(p));
    ds::Divider::across((foot.min_x(), foot.max_x()), foot.min_y()).paint((fl, ctx));
    let row = Rect::new(
        (foot.min_x() + footer.pad, foot.min_y() + ctx.line()),
        (width, footer_h - ctx.line()),
    );
    ui_kit::paint_key_hints((fl, pen.text), (hints, row, &ctx.palette.key_hints(ctx.scale)));
}

/// The panel's geometry, shared by the pieces of [`Modal::paint`].
struct Frame {
    panel: Rect,
    /// The header's and footer's side padding.
    pad: f32,
    header_h: f32,
    /// 0 without a footer.
    footer_h: f32,
    /// Between the header and the footer.
    body: Rect,
}

/// A modal's navigation bar as a control: pressed on its lane, its thumb is held (or the
/// navigation jumps there) and follows the pointer (see [`Modal::nav_grab`]).
#[derive(Debug)]
pub struct NavGrab<'a>(&'a mut Modal);

impl ui_components::control::Control for NavGrab<'_> {
    fn hit(&self, p: Point) -> bool {
        self.0.nav_overflows && self.0.nav_bar.contains(p)
    }

    fn press(&mut self, p: Point, _clicks: u32) -> ui_components::control::Press {
        if self.0.press_nav_bar(p) {
            ui_components::control::Press::Held
        } else {
            ui_components::control::Press::Ignored
        }
    }

    fn drag(&mut self, p: Point) -> bool {
        self.0.drag_nav_bar(p)
    }

    fn release(&mut self) -> bool {
        self.0.release_nav_bar()
    }
}

#[cfg(test)]
#[path = "../tests/unit/modal.rs"]
mod tests;
