//! The tab bar above the editor: navigation buttons (back / forward) and
//! the tabs, with horizontal scrolling when they don't fit.
//!
//! Tabs are compact and flat, on the editor background: the active one has accented
//! text and an accent line below it (over the bar's line); the one under the cursor
//! strengthens its text and gets a subtle line. A file outside the project is tinted
//! faintly in the theme's warning color, with a line of it along the tab's top and its ↗.

use crate::ds::space;
use icons::{IconId, Icons};
use kernel::{Point, Rect, Rgba};
use render_api::{Quad, Scene};
use text_layout::{Font, TextSystem};
use ui_components::ds::Pen;
use ui_kit::{centered_baseline, draw_icon, draw_text};

use crate::Painter;
use crate::palette::Palette;

/// The bar height, in logical pixels.
const HEIGHT: f32 = 36.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabTitle<'a> {
    pub title: &'a str,
    pub dirty: bool,
    /// Pinned: stays first and isn't closed with the group (pin icon).
    pub pinned: bool,
    /// Its group's provisional tab (a file browsed, plan 117): its title in italics.
    pub provisional: bool,
    /// The file icon and its color.
    pub icon: Option<(IconId, Rgba)>,
    /// The view's color (a data source's): a dot on the icon's corner.
    pub accent: Option<Rgba>,
    /// A short mark after the title, in its color (`TX`: a console's transaction open).
    pub badge: Option<(&'a str, Rgba)>,
    /// Locked (read-only): a small padlock after the title.
    pub locked: bool,
    /// A file outside the open project (dropped in, opened from elsewhere): a small ↗ after
    /// the title, the tab tinted, a line along its top.
    pub outside: bool,
    /// Tinted to draw the eye (`TabTone`, resolved): its color and how strongly it shows now
    /// (0..=1, as its animation goes).
    pub tint: Option<(Rgba, f32)>,
}

/// The mark of a file outside the project (↗).
const OUTSIDE_MARK: &str = "arrow-up-right";
/// A tab's mark: its fill's alpha of its tint, the room on each side of its letters and its
/// corners (logical pixels).
const BADGE_FILL: f32 = 0.16;
const BADGE_PAD: f32 = 5.0;
const BADGE_RADIUS: f32 = 4.0;
/// How much of a tab's width must show for it to be in sight (a hint points at it).
const IN_SIGHT: f32 = 0.5;
/// A tinted tab's fill at its strongest (its color's alpha), and its corners (logical).
const TINT_FILL: f32 = 0.18;
const TINT_RADIUS: f32 = 6.0;
/// How far a tinted tab's fill stays from the bar's top and bottom (logical): it sits in
/// the bar, clear of the active tab's underline.
const TINT_INSET: f32 = 4.0;
/// The room between the strip's edge and a hidden-tabs arrow, and after it (logical pixels).
const ARROW_INSET: f32 = 4.0;
/// How far the fade past a hidden-tabs arrow reaches into the tabs (logical pixels).
const OVERFLOW_FADE: f32 = 44.0;
/// The tab bar's buttons (logical pixels): back, forward and the overflow's side, their icon,
/// between back and forward, the menu's icon, the bar's card's corners; a disabled button's
/// icon (of the muted color).
const NAV_BUTTON: f32 = 28.0;
const NAV_ICON: f32 = 16.0;
const NAV_GAP: f32 = 2.0;
const MENU_ICON: f32 = 15.0;
const CARD_RADIUS: f32 = 9.0;
const DISABLED_INK: f32 = 0.35;

impl TabTitle<'_> {
    /// The small muted icons after the title, in order.
    fn marks(&self) -> impl Iterator<Item = &'static str> {
        [(self.locked, "lock"), (self.outside, OUTSIDE_MARK)]
            .into_iter()
            .filter_map(|(on, icon)| on.then_some(icon))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabHit {
    Activate(usize),
    Close(usize),
    Back,
    Forward,
    /// The hidden-tab indicators (left / right): scroll the strip.
    MoreLeft,
    MoreRight,
    /// The editor area all the window (the side and bottom windows hidden), or back.
    Maximize,
}

/// The state of the navigation buttons (enabled / disabled).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Navigation {
    pub can_back: bool,
    pub can_forward: bool,
    /// The editor area takes the window (its button says it goes back).
    pub maximized: bool,
}

#[derive(Debug, Default)]
pub struct TabBar {
    bounds: Rect,
    scale: f32,
    hover: Option<usize>,
    /// Horizontal scroll of the tabs, in physical pixels.
    scroll_x: f32,
    /// The total width of the tabs (from the last paint), for limiting the scroll.
    content_width: f32,
    /// The area where the tabs sit (after the navigation buttons).
    strip: Rect,
    /// The area of the pinned tabs (on the left, not scrolled), and how many they are (the
    /// first ones).
    pinned_area: Rect,
    pinned_tabs: usize,
    /// (tab area, close button area), in screen coordinates.
    rects: Vec<(Rect, Rect)>,
    back: Rect,
    forward: Rect,
    /// The button at its right end: the editor area all the window, or back.
    maximize: Rect,
    /// The buttons of the hidden-tab indicators (empty when nothing is hidden).
    more_left: Rect,
    more_right: Rect,
    /// The active tab must be scrolled into view on the next paint.
    reveal_active: bool,
    /// The indicator under the cursor: `Some(true)` = left.
    hover_more: Option<bool>,
    /// A tab coming or going smoothly (plan 111e).
    motion: motion::TabMotion,
}

mod look;
mod motion;

use look::TabLook;

impl TabBar {
    /// A tab comes or goes at `now` (frames wanted).
    pub fn moving(&self, now: std::time::Instant) -> bool {
        self.motion.animating(now)
    }

    pub fn height(scale: f32) -> f32 {
        (HEIGHT * scale).round()
    }

    pub fn set_bounds(&mut self, bounds: Rect, scale: f32) {
        self.bounds = bounds;
        self.scale = scale;
    }

    pub fn contains(&self, p: Point) -> bool {
        self.bounds.contains(p)
    }

    /// Requests bringing the active tab into the visible area (e.g. after opening / switching).
    pub fn reveal_active(&mut self) {
        self.reveal_active = true;
    }

    /// Horizontal scroll (wheel or trackpad over the bar). `true` if it moved.
    pub fn scroll_by(&mut self, delta: f32) -> bool {
        let before = self.scroll_x;
        let max = (self.content_width - self.strip.size.width).max(0.0);
        self.scroll_x = (self.scroll_x + delta).clamp(0.0, max).round();
        self.scroll_x != before
    }

    /// Updates the tab under the cursor. Returns `true` if it changed (a redraw is needed).
    pub fn hover(&mut self, p: Point) -> bool {
        let hover = self
            .strip
            .contains(p)
            .then(|| self.rects.iter().position(|(r, _)| r.contains(p)))
            .flatten();
        let changed = hover != self.hover;
        self.hover = hover;
        let more = if self.more_left.contains(p) {
            Some(true)
        } else if self.more_right.contains(p) {
            Some(false)
        } else {
            None
        };
        let more_changed = more != self.hover_more;
        self.hover_more = more;
        changed || more_changed
    }

    /// The button under `p` (navigation, close tab) and its area (for the tooltip).
    pub fn hit_rect(&self, p: Point) -> Option<(Rect, TabHit)> {
        let hit = self.hit(p)?;
        let rect = match hit {
            TabHit::Back => self.back,
            TabHit::Forward => self.forward,
            TabHit::Maximize => self.maximize,
            TabHit::Close(i) => self.rects.get(i)?.1,
            TabHit::Activate(_) | TabHit::MoreLeft | TabHit::MoreRight => return None,
        };
        Some((rect, hit))
    }

    pub fn hit(&self, p: Point) -> Option<TabHit> {
        if self.maximize.contains(p) {
            return Some(TabHit::Maximize);
        }
        if self.back.contains(p) {
            return Some(TabHit::Back);
        }
        if self.forward.contains(p) {
            return Some(TabHit::Forward);
        }
        if self.more_left.contains(p) {
            return Some(TabHit::MoreLeft);
        }
        if self.more_right.contains(p) {
            return Some(TabHit::MoreRight);
        }
        if !self.strip.contains(p) && !self.pinned_area.contains(p) {
            return None;
        }
        let index = self.rects.iter().position(|(r, _)| r.contains(p))?;
        let close = self.rects[index].1;
        // The close click area is slightly larger than the icon.
        let pad = 4.0 * self.scale;
        let target = Rect::new(
            (close.min_x() - pad, close.min_y() - pad),
            (close.size.width + 2.0 * pad, close.size.height + 2.0 * pad),
        );
        Some(if target.contains(p) { TabHit::Close(index) } else { TabHit::Activate(index) })
    }

    /// Where a tab dropped at `p` (dragged from elsewhere) would go: the insertion index and
    /// the vertical line that shows it. `None` if `p` isn't on the bar.
    pub fn drop_target(&self, p: Point) -> Option<(usize, Rect)> {
        if !self.bounds.contains(p) {
            return None;
        }
        let index = self
            .rects
            .iter()
            .position(|(r, _)| p.x < r.min_x() + r.size.width / 2.0)
            .unwrap_or(self.rects.len());
        let x = match self.rects.get(index) {
            Some((r, _)) => r.min_x(),
            None => self.rects.last().map_or(self.strip.min_x(), |(r, _)| r.max_x()),
        };
        let w = (2.0 * self.scale).round().max(1.0);
        let pad = (8.0 * self.scale).round();
        let marker = Rect::new(
            ((x - w / 2.0).round(), self.bounds.min_y() + pad),
            (w, (self.bounds.size.height - 2.0 * pad).max(0.0)),
        );
        Some((index, marker))
    }

    /// The area of tab `i` (from the last paint).
    pub fn tab_rect(&self, i: usize) -> Option<Rect> {
        self.rects.get(i).map(|(r, _)| *r)
    }

    /// Where tab `i` is, only while it's in sight: at least [`IN_SIGHT`] of its width shows —
    /// in the pinned area, or in the strip clear of the hidden tabs' buttons (a tab revealed
    /// sits right by them).
    pub fn visible_tab_rect(&self, i: usize) -> Option<Rect> {
        let r = self.tab_rect(i)?;
        let shown = |from: f32, to: f32| (r.max_x().min(to) - r.min_x().max(from)).max(0.0);
        // A pinned one shows in its own area; the others only in the strip (one scrolled
        // left lies under the pinned ones, unseen).
        if i < self.pinned_tabs {
            let pinned = self.pinned_area;
            let seen = shown(pinned.min_x(), pinned.max_x());
            return (r.size.width > 0.0 && seen >= r.size.width * IN_SIGHT).then_some(r);
        }
        let mut from = self.strip.min_x();
        let mut to = self.strip.max_x();
        if self.more_left.size.width > 0.0 {
            from = from.max(self.more_left.max_x());
        }
        if self.more_right.size.width > 0.0 {
            to = to.min(self.more_right.min_x());
        }
        let seen = shown(from, to);
        (r.size.width > 0.0 && seen >= r.size.width * IN_SIGHT).then_some(r)
    }

    /// Scrolls the strip by a "page" (as much as fits, minus a bit), left or right.
    pub fn page(&mut self, right: bool) -> bool {
        let page = (self.strip.size.width * 0.7).max(1.0);
        self.scroll_by(if right { page } else { -page })
    }

    /// The hidden-tab indicators: at the strip's edge, a translucent fade ("glass")
    /// in the bar color and a round, semi-transparent button with the arrow toward the tabs.
    fn paint_overflow(&mut self, icons: &Icons, scene: &mut Scene, palette: &Palette) {
        let s = self.scale;
        let px = |v: f32| (v * s).round();
        let line = s.round().max(1.0);
        let strip = self.strip;
        let max = (self.content_width - strip.size.width).max(0.0);
        let left = self.scroll_x > 0.5;
        let right = self.scroll_x < max - 0.5;
        self.more_left = Rect::default();
        self.more_right = Rect::default();
        if !left && !right {
            return;
        }
        let layer = scene.push_layer(Some(strip));
        let height = strip.size.height - line;
        let button = px(NAV_BUTTON);
        // Under the arrow the bar's own color, so a tab's name never shows through it; the
        // fade starts past it.
        let solid = px(ARROW_INSET) + button + px(ARROW_INSET);
        let fade = px(OVERFLOW_FADE);
        let top = (strip.min_y() + (height - button) / 2.0).round();
        for (show, from_left) in [(left, true), (right, false)] {
            if !show {
                continue;
            }
            let ground = if from_left {
                Rect::new((strip.min_x(), strip.min_y()), (solid, height))
            } else {
                Rect::new((strip.max_x() - solid, strip.min_y()), (solid, height))
            };
            layer.quad(Quad::filled(ground, palette.tab_bar_background));
            // The fade ("glass") past it: nearly opaque, then smoothly fading toward the
            // inside, in fine strips.
            const STEPS: usize = 24;
            let step = fade / STEPS as f32;
            for i in 0..STEPS {
                let t = (i as f32 + 0.5) / STEPS as f32;
                let alpha = 0.97 * (1.0 - t * t * (3.0 - 2.0 * t));
                let x = if from_left {
                    strip.min_x() + solid + i as f32 * step
                } else {
                    strip.max_x() - solid - (i + 1) as f32 * step
                };
                layer.quad(Quad::filled(
                    Rect::new((x.floor(), strip.min_y()), (step.ceil() + 1.0, height)),
                    palette.tab_bar_background.with_alpha(alpha),
                ));
            }
            // The arrow, without a background; the click area is an invisible square around it.
            let x = if from_left {
                strip.min_x() + px(ARROW_INSET)
            } else {
                strip.max_x() - px(ARROW_INSET) - button
            };
            let rect = Rect::new((x, top), (button, button));
            let hovered = self.hover_more == Some(from_left);
            if let Some(id) = icons.id(if from_left { "chevron-left" } else { "chevron-right" }) {
                let size = px(NAV_ICON);
                let r = Rect::new(
                    (rect.min_x() + (button - size) / 2.0, rect.min_y() + (button - size) / 2.0),
                    (size, size),
                );
                let color = if hovered { palette.accent } else { palette.text };
                draw_icon((layer, icons), (id, r, color));
            }
            if from_left {
                self.more_left = rect;
            } else {
                self.more_right = rect;
            }
        }
    }

    pub fn paint(
        &mut self,
        (tabs, active): (&[TabTitle<'_>], usize),
        navigation: Navigation,
        painter: Painter<'_>,
    ) {
        let Painter { text, scene, palette, icons } = painter;
        let look = TabLook::new((self.bounds, self.scale), (text, palette, icons));
        let (b, line) = (self.bounds, look.line);
        let px = |v: f32| look.px(v);
        let layer = scene.push_layer(Some(b));
        self.paint_bar(layer, &look, navigation);

        // The tab widths, so we know how far it can scroll and where the active tab is.
        let mut widths = tab_widths(tabs, (text, &look));
        // The pinned tabs (always first) stay put on the left; the rest scroll next to them.
        let pinned_n = tabs.iter().take_while(|t| t.pinned).count();
        let full = self.strip;
        // A tab coming grows into its room; one gone leaves its room closing.
        let titles: Vec<&str> = tabs.iter().map(|t| t.title).collect();
        let now = kernel::time::now();
        let moving = self.motion.follow(&titles, &widths, now);
        // A tab coming or going (started just now too) asks for its own frames while the bar
        // is drawn.
        if self.moving(now) {
            scene.want_frame(now, "tabs");
        }
        let whole = widths.clone();
        let growing = match moving {
            Some(motion::Moving::Growing { at, width, .. }) => {
                widths[at] = width;
                Some(at)
            }
            _ => None,
        };
        self.split_strip(&widths, pinned_n, active);
        let mut xs = self.tab_positions(&widths, pinned_n, full.min_x());
        if let Some(motion::Moving::Closing { at, width }) = moving {
            xs.iter_mut().skip(at).for_each(|x| *x += width);
        }

        self.rects.clear();
        let mut rects = vec![(Rect::default(), Rect::default()); tabs.len()];
        // First the scrolled ones (clipped to their area), then the pinned ones, on top.
        for pinned_pass in [false, true] {
            let clip = if pinned_pass { self.pinned_area } else { self.strip };
            if pinned_pass && pinned_n > 0 && self.scroll_x > 0.5 {
                // A thin line between the pinned ones and the tabs scrolled underneath them.
                let edge = Rect::new(
                    (self.strip.min_x() - line, b.min_y() + px(space::SM)),
                    (line, b.size.height - px(space::LG)),
                );
                scene.push_layer(None).quad(Quad::filled(edge, palette.card_border));
            }
            let layer = scene.push_layer(Some(clip));
            for (i, tab) in tabs.iter().enumerate() {
                if (i < pinned_n) != pinned_pass || growing == Some(i) {
                    continue;
                }
                let slot = look.slot((xs[i], widths[i]), i == active, self.hover == Some(i));
                look.paint_tab((layer, text), tab, slot);
                rects[i] = (slot.rect, slot.close);
            }
            // The tab growing in: drawn whole, shown as far as it grew.
            if let Some(i) = growing.filter(|&i| (i < pinned_n) == pinned_pass) {
                let room = Rect::new((xs[i], b.min_y()), (widths[i], b.size.height));
                let layer = scene.push_layer(room.intersect(&clip).or(Some(room)));
                let slot = look.slot((xs[i], whole[i]), i == active, self.hover == Some(i));
                look.paint_tab((layer, text), &tabs[i], slot);
                rects[i] = (
                    Rect::new((xs[i], slot.rect.min_y()), (widths[i], slot.rect.size.height)),
                    slot.close,
                );
            }
        }
        self.rects = rects;
        self.paint_overflow(icons, scene, palette);
    }

    /// The bar background (rounded at the top, following the card's corners) and bottom
    /// line; the navigation buttons, separated from the tabs by a vertical line. Sets the
    /// tabs' strip (after them).
    fn paint_bar(
        &mut self,
        layer: &mut render_api::Layer,
        look: &TabLook<'_>,
        navigation: Navigation,
    ) {
        let (b, line, palette, icons) = (self.bounds, look.line, look.palette, look.icons);
        let px = |v: f32| look.px(v);
        let card_radius = px(CARD_RADIUS);
        layer.quad(
            Quad::filled(
                Rect::new((b.min_x(), b.min_y()), (b.size.width, b.size.height + card_radius)),
                palette.tab_active_background,
            )
            .rounded(card_radius),
        );
        let ctx = crate::ds::Ctx::new(palette, look.scale);
        crate::ds::Divider::across((b.min_x(), b.max_x()), b.max_y() - line)
            .card()
            .paint((&mut *layer, &ctx));
        let button = px(NAV_BUTTON);
        let nav_top = (b.min_y() + (b.size.height - button) / 2.0).round();
        self.back = Rect::new((b.min_x() + px(space::SM), nav_top), (button, button));
        self.forward = Rect::new((self.back.max_x() + px(NAV_GAP), nav_top), (button, button));
        for (rect, name, enabled) in [
            (self.back, "arrow-left", navigation.can_back),
            (self.forward, "arrow-right", navigation.can_forward),
        ] {
            if let Some(id) = icons.id(name) {
                let color = if enabled {
                    palette.text_muted
                } else {
                    palette.text_muted.with_alpha(DISABLED_INK)
                };
                let size = px(NAV_ICON);
                let r = Rect::new(
                    (
                        rect.min_x() + (rect.size.width - size) / 2.0,
                        rect.min_y() + (rect.size.height - size) / 2.0,
                    ),
                    (size, size),
                );
                draw_icon((layer, icons), (id, r, color));
            }
        }
        let divider = self.forward.max_x() + px(space::SM);
        let card = palette.card_border;
        crate::ds::Divider::down(divider, (b.min_y(), b.max_y() - line))
            .color(card)
            .paint((layer, &ctx));
        // At the right end, after a line: the editor area all the window, or back (as the
        // bottom window's own button).
        self.maximize = Rect::new((b.max_x() - px(space::SM) - button, nav_top), (button, button));
        let right_divider = self.maximize.min_x() - px(space::SM);
        let at = (right_divider, b.min_y(), b.max_y() - line);
        crate::ds::Divider::down(at.0, (at.1, at.2)).color(card).paint((layer, &ctx));
        let icon = if navigation.maximized { "minimize-2" } else { "maximize-2" };
        if let Some(id) = icons.id(icon) {
            let size = px(MENU_ICON);
            let r = Rect::new(
                (
                    (self.maximize.min_x() + (button - size) / 2.0).round(),
                    (self.maximize.min_y() + (button - size) / 2.0).round(),
                ),
                (size, size),
            );
            draw_icon((layer, icons), (id, r, palette.text_muted));
        }
        // The right margin: the tabs don't touch the line before the button.
        let right_margin = px(space::XS);
        let width = (right_divider - divider - line - right_margin).max(0.0);
        // Also includes the bottom line: the active tab covers it.
        self.strip = Rect::new((divider + line, b.min_y()), (width, b.size.height));
    }

    /// Splits the strip into the pinned tabs' area and the scrolled one; how far the tabs
    /// can scroll, the active one brought into view when asked.
    fn split_strip(&mut self, widths: &[f32], pinned_n: usize, active: usize) {
        let px = |v: f32| (v * self.scale).round();
        let pinned_w: f32 = widths[..pinned_n].iter().sum();
        self.pinned_tabs = pinned_n;
        let full = self.strip;
        self.pinned_area = Rect::new((full.min_x(), full.min_y()), (pinned_w, full.size.height));
        self.strip = Rect::new(
            (full.min_x() + pinned_w, full.min_y()),
            ((full.size.width - pinned_w).max(0.0), full.size.height),
        );
        self.content_width = widths[pinned_n..].iter().sum::<f32>() + px(space::SM);
        if self.reveal_active && active < pinned_n {
            self.reveal_active = false;
        }
        if self.reveal_active && active < widths.len() {
            let start: f32 = widths[pinned_n..active].iter().sum();
            let end = start + widths[active];
            let view = self.strip.size.width;
            if start < self.scroll_x {
                self.scroll_x = start;
            } else if end > self.scroll_x + view {
                self.scroll_x = end - view + px(space::SM);
            }
            self.reveal_active = false;
        }
        self.scroll_x =
            self.scroll_x.clamp(0.0, (self.content_width - self.strip.size.width).max(0.0)).round();
    }

    /// The tabs' left edges: the pinned ones from `start` (the bar's), the rest after them,
    /// scrolled.
    fn tab_positions(&self, widths: &[f32], pinned_n: usize, start: f32) -> Vec<f32> {
        let mut xs = Vec::with_capacity(widths.len());
        let mut x = start;
        for (i, w) in widths.iter().enumerate() {
            if i == pinned_n {
                x = self.strip.min_x() - self.scroll_x;
            }
            xs.push(x);
            x += w;
        }
        xs
    }
}

/// Each tab's width: its padding, icon, title (at most its widest), marks, badge and ×.
fn tab_widths(tabs: &[TabTitle<'_>], (text, look): (&mut TextSystem, &TabLook<'_>)) -> Vec<f32> {
    let mut widths = Vec::with_capacity(tabs.len());
    for tab in tabs {
        let label = text.shape_line(tab.title, look.title_font(true, tab.provisional));
        let label_w = label.width.min(look.title_max());
        let icon_space = if tab.icon.is_some() { look.icon + look.gap * 0.75 } else { 0.0 };
        let badge = tab.badge.map_or(0.0, |(b, _)| look.badge_width(text, b) + look.gap * 0.75);
        let marks = tab.marks().count() as f32 * look.mark_width();
        widths.push(
            (look.padding
                + icon_space
                + label_w
                + marks
                + badge
                + look.gap
                + look.close_size
                + look.padding * 0.75)
                .round(),
        );
    }
    widths
}
#[cfg(test)]
#[path = "../../tests/unit/tab_bar.rs"]
mod tests;
