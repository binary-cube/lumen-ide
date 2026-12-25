//! The projects sharing a window, as squares with their initials one under the other: the
//! one on screen ringed, a dot on those where something waits, a "+" under them. More than
//! [`VISIBLE`] scroll by the wheel, without a bar: a curtain with an arrow says there are
//! more. A square dragged along the rail changes its place; let go away from it, the
//! project leaves the window. What the squares' menu and the "+" do is a module's
//! ([`ProjectRailProvider`]); the rail only says what was asked ([`RailEvent`]).

use kernel::{Point, Rect};
use render_api::Quad;
use ui_kit::access::{self, Described, Role};
use workbench_model::{ProjectWindow, WorkbenchHost};

use crate::ds::{self, Axis, Pen, ScenePen, ScrollHintsSpec, space};
use crate::{ScrollState, Tip, ViewMenuEntry, drag_card, tag_colors};

/// The icons of the window's side strips (logical pixels): the squares and the "+" are as
/// large.
pub const STRIP_ICON: f32 = 18.0;

/// The squares seen at once: more scroll.
pub const VISIBLE: usize = 4;

/// A square's side, the room between two, and the ring around the one on screen: its
/// distance from the square and its width (logical pixels).
const SIDE: f32 = STRIP_ICON;
const GAP: f32 = 10.0;
const RING_OUT: f32 = 2.5;
const RING: f32 = 1.5;
/// The ring's corners: the square's, further out (logical pixels).
const RING_RADIUS: f32 = 7.0;
/// The "+" (its button's side, its icon's), and the line under it (its inset).
const ADD: f32 = 24.0;
const ADD_ICON: f32 = STRIP_ICON;
const LINE_INSET: f32 = 10.0;
/// How far a pressed square moves before it's dragged (logical pixels).
const DRAG_FROM: f32 = 5.0;
/// How far beside the rail a square let go leaves the window (logical pixels): nearer, it
/// goes back to its place.
const OUT_FROM: f32 = 48.0;
/// The place a dragged square would take, faintly in the accent.
const DROP_LINE: f32 = 2.0;

/// What a module offers on the rail; without one contributed, projects don't share windows.
pub trait ProjectRailProvider: std::fmt::Debug + Send + Sync {
    /// The "+": its command (`CommandId`'s) and what its tooltip says.
    fn add(&self) -> (&'static str, String);
    /// The menu of `project`'s square (`open`: every open project).
    fn menu(&self, project: &ProjectWindow, open: &[ProjectWindow]) -> Vec<ViewMenuEntry>;
    /// A row of that menu chosen (its id). `false`: not one of its own, or not done.
    fn run(&self, row: &str, host: &mut dyn WorkbenchHost) -> bool;
}

extensions::shows!(std::sync::Arc<dyn ProjectRailProvider>);

/// What was asked on the rail; each project by its [`ProjectWindow::window`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RailEvent {
    /// Its square clicked.
    Chosen(u64),
    /// The "+" clicked.
    Add,
    /// Dragged to another place in the group.
    Placed { window: u64, place: usize },
    /// Let go away from the rail, there (in the window's points, maybe outside it).
    Out { window: u64, at: Point },
}

/// A press on a square: which, where it began, where the mouse is, whether it's dragged.
#[derive(Debug, Clone, Copy)]
struct Press {
    window: u64,
    from: Point,
    at: Point,
    dragged: bool,
}

/// What's under the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Over {
    Project(u64),
    Add,
}

#[derive(Debug, Default)]
pub struct ProjectRail {
    projects: Vec<ProjectWindow>,
    add_tip: String,
    scale: f32,
    /// The whole rail, the squares' part of it, the "+".
    bounds: Rect,
    view: Rect,
    add: Rect,
    /// The squares as drawn last (the part of each in view).
    squares: Vec<(Rect, u64)>,
    scroll: ScrollState,
    /// The one on screen when last laid out: brought in view as it changes.
    current: Option<u64>,
    hover: Option<Over>,
    press: Option<Press>,
}

impl ProjectRail {
    /// The projects it shows (none: it isn't there), by their places.
    pub fn set(&mut self, projects: Vec<ProjectWindow>, add_tip: String) {
        if projects.is_empty() {
            *self = Self::default();
            return;
        }
        self.projects = projects;
        self.add_tip = add_tip;
    }

    pub fn is_shown(&self) -> bool {
        !self.projects.is_empty()
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Laid out at the top of `strip`; the height it takes there (0 without projects).
    pub fn lay(&mut self, strip: Rect, scale: f32) -> f32 {
        self.scale = scale;
        if !self.is_shown() {
            return 0.0;
        }
        let px = |v: f32| (v * scale).round();
        let step = px(SIDE) + px(GAP);
        let rest = px(space::SM) + px(ADD) + 2.0 * px(GAP);
        // A short window shows fewer (one at least).
        let fit = ((strip.size.height - rest) / step).floor().max(1.0) as usize;
        let seen = self.projects.len().min(VISIBLE).min(fit) as f32;
        let top = strip.min_y() + px(space::SM) - px(GAP) / 2.0;
        self.view = Rect::new((strip.min_x(), top), (strip.size.width, seen * step));
        let x = (strip.min_x() + (strip.size.width - px(ADD)) / 2.0).round();
        self.add = Rect::new((x, self.view.max_y() + px(GAP) / 2.0), (px(ADD), px(ADD)));
        let height = self.add.max_y() + px(GAP) - strip.min_y();
        self.bounds = Rect::new((strip.min_x(), strip.min_y()), (strip.size.width, height));
        self.scroll.set_viewport(self.view.size.height);
        self.scroll.measure(0.0, step * self.projects.len() as f32);
        // The one on screen changed: its square in view.
        let current = self.projects.iter().find(|p| p.current).map(|p| p.window);
        if current != self.current {
            self.current = current;
            if let Some(at) = self.projects.iter().position(|p| Some(p.window) == current) {
                let y = self.scroll.origin(self.view.min_y()) + at as f32 * step;
                let row = Rect::new((self.view.min_x(), y), (self.view.size.width, step));
                self.scroll.keep_visible(row, self.view);
            }
        }
        self.squares.clear();
        let origin = self.scroll.origin(self.view.min_y());
        let x = (strip.min_x() + (strip.size.width - px(SIDE)) / 2.0).round();
        for (i, project) in self.projects.iter().enumerate() {
            let y = (origin + i as f32 * step + px(GAP) / 2.0).round();
            self.squares.push((Rect::new((x, y), (px(SIDE), px(SIDE))), project.window));
        }
        height
    }

    /// What's at `p`: a square's whole step (nothing between two to miss), the "+".
    fn over(&self, p: Point) -> Option<(Rect, Over)> {
        if self.add.contains(p) && self.is_shown() {
            return Some((self.add, Over::Add));
        }
        if !self.view.contains(p) {
            return None;
        }
        let half = (GAP * self.scale).round() / 2.0;
        self.squares
            .iter()
            .find(|(r, _)| (r.min_y() - half..r.max_y() + half).contains(&p.y))
            .map(|(r, window)| (*r, Over::Project(*window)))
    }

    /// The project whose square is at `p`, with the square.
    pub fn project_at(&self, p: Point) -> Option<(Rect, &ProjectWindow)> {
        let (rect, Over::Project(window)) = self.over(p)? else { return None };
        Some((rect, self.projects.iter().find(|p| p.window == window)?))
    }

    /// A press on it (`true`: taken); what it means comes at the release.
    pub fn press(&mut self, p: Point) -> bool {
        match self.over(p) {
            Some((_, Over::Project(window))) => {
                self.press = Some(Press { window, from: p, at: p, dragged: false });
                true
            }
            other => other.is_some(),
        }
    }

    /// The mouse moved with a square pressed: `None` without one, else whether to redraw.
    pub fn drag(&mut self, p: Point) -> Option<bool> {
        let far = DRAG_FROM * self.scale;
        let press = self.press.as_mut()?;
        press.at = p;
        press.dragged |= (p.x - press.from.x).hypot(p.y - press.from.y) >= far;
        Some(press.dragged)
    }

    /// A square is held (the mouse is its until it's let go).
    pub fn held(&self) -> bool {
        self.press.is_some()
    }

    /// The press given up (Esc, the window left): nothing asked.
    pub fn cancel(&mut self) -> bool {
        self.press.take().is_some()
    }

    /// The mouse let go: what was asked of a square held.
    pub fn release(&mut self) -> Option<RailEvent> {
        let Press { window, at, dragged, .. } = self.press.take()?;
        if !dragged {
            return Some(RailEvent::Chosen(window));
        }
        if let Some(place) = self.place_at(at) {
            let own = self.projects.iter().position(|p| p.window == window)?;
            return (place != own).then_some(RailEvent::Placed { window, place });
        }
        self.is_out(at).then_some(RailEvent::Out { window, at })
    }

    /// The "+" is at `p`.
    pub fn add_at(&self, p: Point) -> bool {
        matches!(self.over(p), Some((_, Over::Add)))
    }

    /// The place a square let go at `p` takes: only over the rail.
    fn place_at(&self, p: Point) -> Option<usize> {
        if !self.bounds.contains(p) {
            return None;
        }
        let step = ((SIDE * self.scale).round() + (GAP * self.scale).round()).max(1.0);
        let at = ((p.y - self.scroll.origin(self.view.min_y())) / step).floor().max(0.0);
        Some((at as usize).min(self.projects.len().saturating_sub(1)))
    }

    /// `p` is far enough from the rail for a project to leave the window.
    fn is_out(&self, p: Point) -> bool {
        let far = OUT_FROM * self.scale;
        p.x > self.bounds.max_x() + far
            || p.x < self.bounds.min_x() - far
            || p.y < self.bounds.min_y() - far
    }

    /// The mouse at `p`: `true` if what's lit changed.
    pub fn hover(&mut self, p: Point) -> bool {
        let over = self.over(p).map(|(_, over)| over);
        std::mem::replace(&mut self.hover, over) != over
    }

    /// The mouse is over a square or the "+".
    pub fn is_hovered(&self) -> bool {
        self.hover.is_some()
    }

    /// The wheel at `p`: `None` when it isn't the rail's, else whether it moved.
    pub fn wheel(&mut self, p: Point, dy: f32) -> Option<bool> {
        if !self.is_shown() || !self.view.contains(p) {
            return None;
        }
        Some(self.scroll.scroll_by(dy))
    }

    /// What it says at `p`: a project's name and where it is, the "+"'s.
    pub fn tip_at(&self, p: Point) -> Option<Tip> {
        if self.held() {
            return None;
        }
        match self.over(p)? {
            (rect, Over::Add) => Some(Tip::new(rect, self.add_tip.clone())),
            (rect, Over::Project(window)) => {
                let project = self.projects.iter().find(|p| p.window == window)?;
                Some(Tip::new(rect, format!("{} · {}", project.name, project.path.display())))
            }
        }
    }

    /// Drawn where it was laid out last.
    pub fn paint(&mut self, pen: &mut ScenePen<'_, '_>) {
        if !self.is_shown() {
            return;
        }
        let layer = pen.scene.push_layer(Some(self.view));
        let mut squares = Pen { layer, text: pen.text, icons: pen.icons, ds: pen.ds };
        for ((rect, _), project) in self.squares.iter().zip(&self.projects) {
            self.paint_square(&mut squares, *rect, project);
        }
        if self.scroll.overflows() {
            let offset = self.scroll.offset();
            let spec = ScrollHintsSpec {
                area: self.view,
                axis: Axis::Vertical,
                before: offset > 0.5,
                after: offset < self.scroll.max() - 0.5,
                background: pen.ds.palette.window_background,
                chip: false,
            };
            let layer = pen.scene.push_layer(Some(self.view));
            ds::scroll_hints((layer, pen.icons, pen.ds), spec);
        }
        let layer = pen.scene.push_layer(None);
        let spec = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
            .icon("plus")
            .icon_size(ADD_ICON)
            .hovered(self.hover == Some(Over::Add));
        let name = self.add_tip.as_str();
        access::group(
            || Described::new(Role::Button, name, self.add),
            || {
                let mut pen =
                    Pen { layer: &mut *layer, text: pen.text, icons: pen.icons, ds: pen.ds };
                ds::button(&mut pen, self.add, spec);
            },
        );
        let inset = pen.ds.px(LINE_INSET);
        let y = (self.bounds.max_y() - pen.ds.px(GAP) / 2.0).round();
        ds::Divider::across((self.bounds.min_x() + inset, self.bounds.max_x() - inset), y)
            .fade(ds::Fade::BothEnds)
            .paint((layer, pen.ds));
        self.paint_drop(layer, pen.ds);
    }

    /// `project`'s square: its initials, its ring while it's on screen (fainter under the
    /// mouse), its dot while something waits there; faint while it's dragged.
    fn paint_square(&self, pen: &mut Pen<'_, '_>, rect: Rect, project: &ProjectWindow) {
        let ctx = pen.ds;
        let dragged = self.press.is_some_and(|p| p.dragged && p.window == project.window);
        let hovered = self.hover == Some(Over::Project(project.window));
        access::group(
            || {
                Described::new(Role::Tab, project.name.as_str(), rect)
                    .key(project.window)
                    .selected(project.current)
            },
            || {
                if project.current || hovered {
                    let out = ctx.px(RING_OUT).round();
                    let ring = Rect::new(
                        (rect.min_x() - out, rect.min_y() - out),
                        (rect.size.width + 2.0 * out, rect.size.height + 2.0 * out),
                    );
                    let p = ctx.palette;
                    let color = if project.current { p.accent } else { p.card_border };
                    let quad = Quad::filled(ring, kernel::Rgba::TRANSPARENT)
                        .rounded(ctx.px(RING_RADIUS).round())
                        .bordered(ctx.px(RING).round().max(1.0), ctx.fade(color));
                    pen.layer.quad(quad);
                }
                let mut color = tag_colors::project(&project.name);
                if dragged {
                    color = color.with_alpha(0.4);
                }
                ds::Avatar::new(&project.name, color).solid().paint(pen, rect);
                if project.attention {
                    let badge = ds::DotBadge {
                        kind: ds::BadgeKind::Count,
                        lit: false,
                        outline: ctx.palette.window_background,
                    };
                    let corner = Point::new(rect.max_x(), rect.min_y());
                    ds::dot_badge((pen.layer, ctx), corner, badge);
                }
            },
        );
    }

    /// Where the dragged square would go: a line above (or under) the place it takes.
    fn paint_drop(&self, layer: &mut render_api::Layer, ctx: &ds::Ctx<'_>) {
        let Some(press) = self.press.filter(|p| p.dragged) else { return };
        let Some(place) = self.place_at(press.at) else { return };
        let Some(own) = self.projects.iter().position(|p| p.window == press.window) else { return };
        let Some((rect, _)) = self.squares.get(place).filter(|_| place != own) else { return };
        let half = ctx.px(GAP) / 2.0;
        let y = if place < own { rect.min_y() - half } else { rect.max_y() + half };
        let h = ctx.px(DROP_LINE).round().max(1.0);
        let line = Rect::new((rect.min_x(), (y - h / 2.0).round()), (rect.size.width, h));
        layer.quad(Quad::filled(line, ctx.fade(ctx.palette.accent)).rounded(h / 2.0));
    }

    /// The square dragged, by the mouse: over everything in the window.
    pub fn paint_dragged(&self, pen: &mut ScenePen<'_, '_>) {
        let Some(press) = self.press.filter(|p| p.dragged) else { return };
        let Some(project) = self.projects.iter().find(|p| p.window == press.window) else { return };
        let icon = if self.is_out(press.at) { "external-link" } else { "folder" };
        let lead =
            drag_card::Lead::Icon(pen.icons.id_or_file(icon), tag_colors::project(&project.name));
        let layer = pen.scene.push_layer(None);
        let mut pen = Pen { layer, text: pen.text, icons: pen.icons, ds: pen.ds };
        drag_card::paint(&mut pen, (lead, &project.name), press.at);
    }
}

#[cfg(test)]
#[path = "../tests/unit/project_rail.rs"]
mod tests;
