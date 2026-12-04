//! The web pages shown over the views: which are seen (a tab in front, a window not hidden), what floats over them (a menu, a card: holes in the page or its picture shown instead), what they tell their views and what they get.

use super::*;

impl Workbench {
    /// The pages the tabs' views have the system's web engine show (each with whether it's
    /// seen: its tab the active one of its group, its view shown, the window not hidden).
    /// A page under a floating overlay (a notification's card) counts as unseen: nothing the
    /// app draws goes over it.
    /// What an app page told: handed to the view that has it (a tab's, a side window's);
    /// `false` if none has it any more.
    pub fn web_event(&mut self, page: u128, event: ui_workbench::WebEvent) -> bool {
        let owns = |p: Option<ui_workbench::WebPage>| p.is_some_and(|p| p.id == page);
        for tab in all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
            if let Some(web) = tab.viewer.as_mut().and_then(|v| v.viewer.web_mut())
                && owns(web.web_page())
            {
                web.web_event(page, event);
                return true;
            }
        }
        for side in &mut self.tools.sides {
            if owns(side.panel.web_page()) {
                side.panel.web_event(page, event);
                return true;
            }
        }
        tracing::debug!("a page's message for a view gone let go");
        false
    }

    /// What the views (the tabs', the side windows') have for their app pages.
    pub fn take_web_sends(&mut self) -> Vec<(u128, String)> {
        let mut sends = Vec::new();
        for tab in all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
            if let Some(web) = tab.viewer.as_mut().and_then(|v| v.viewer.web_mut()) {
                sends.extend(web.take_web_sends());
            }
        }
        for side in &mut self.tools.sides {
            sends.extend(side.panel.take_web_sends());
        }
        sends
    }

    /// The views' pages (the system's web engine's), each with where it stands: its view not
    /// seen, seen with a window over it (the window open over the editor isn't counted
    /// here), or seen.
    pub fn web_pages(&self) -> Vec<(ui_workbench::WebPage, Sight)> {
        let pages: Vec<(ui_workbench::WebPage, bool)> = self.views_pages().collect();
        if pages.is_empty() {
            return Vec::new();
        }
        let floating = self.floating_areas();
        // What floats over a page shows through it where pages can have holes (macOS,
        // Windows): nothing to make room for then, only what covers more (files dragged in)
        // hides it. Elsewhere a window that stays (the bar's, pinned; the resources' pills in the
        // corner) over a page's lower half makes it shorter, ending above it — hidden, it
        // would stay hidden as long as it's pinned — and any other window over a page hides
        // it while it's open (a page is the system's view, always over what the app draws).
        let held: Vec<kernel::Rect> = if self.page_holes_ok {
            [self.status_popover.bounds(), self.resource_pills.bounds(), self.toasts.bounds()]
                .into_iter()
                .flatten()
                .collect()
        } else {
            Vec::new()
        };
        let pinned = self.pinned_over_pages();
        pages
            .into_iter()
            .map(|(mut page, seen)| {
                page.area = self.above_pinned(page.area, &pinned);
                let under = floating
                    .iter()
                    .filter(|r| !pinned.contains(&Some(**r)) && !held.contains(r))
                    .any(|r| r.intersect(&page.area).is_some());
                let sight = match () {
                    _ if !seen || page.area.size.height <= 0.0 => Sight::Away,
                    _ if under => Sight::Under,
                    _ => Sight::Shown,
                };
                (page, sight)
            })
            .collect()
    }

    /// The views' pages, each with whether its view is seen: the tabs', then a side or
    /// bottom window's (a Services tab's preview) while it's shown. Walked, nothing gathered.
    pub(super) fn views_pages(&self) -> impl Iterator<Item = (ui_workbench::WebPage, bool)> + '_ {
        let tabs = all_tabs(&self.tabs, &self.editors.groups).filter_map(|tab| {
            let v = tab.viewer.as_ref()?;
            Some((v.viewer.web()?.web_page()?, v.shown))
        });
        let sides = self.tools.sides.iter().filter(|s| s.parked_since.is_none());
        tabs.chain(sides.filter_map(|s| Some((s.panel.web_page()?, true))))
    }

    /// The windows that stay over the pages where they can't have holes (the bar's, pinned;
    /// the resources' pills): a page ends above them.
    pub(super) fn pinned_over_pages(&self) -> [Option<kernel::Rect>; 2] {
        if self.page_holes_ok {
            return [None, None];
        }
        let popover = self.status_popover.bounds().filter(|_| self.status_popover.pinned());
        let pills = self.resource_pills.bounds().filter(|_| self.resource_pills.is_open());
        [popover, pills]
    }

    /// `area` (a page's) ending above the `pinned` windows over it.
    pub(super) fn above_pinned(
        &self,
        area: kernel::Rect,
        pinned: &[Option<kernel::Rect>; 2],
    ) -> kernel::Rect {
        let gap = ui_workbench::ds::POPOVER_GAP * self.scale;
        pinned.iter().flatten().fold(area, |area, r| above(area, *r, gap))
    }

    /// The corners of a page at `area` (physical) to round as the card it's in (the
    /// editor's, a side or bottom window's): those on a card's corner (within its border),
    /// and their radius — `(radius, corners)`, the corners as [`platform_api::Corners`]'
    /// bits (none: square).
    pub fn page_corners(&self, area: kernel::Rect) -> render_api::ImageCorners {
        let radius = (CARD_RADIUS * self.scale).round();
        let near = self.scale.round().max(1.0) + 1.0;
        let cards = std::iter::once(self.card).chain(self.tools.sides.iter().map(|s| s.bounds));
        for card in cards {
            if card.intersect(&area).is_none() {
                continue;
            }
            let left = (area.min_x() - card.min_x()).abs();
            let right = (card.max_x() - area.max_x()).abs();
            let top = (area.min_y() - card.min_y()).abs();
            let bottom = (card.max_y() - area.max_y()).abs();
            let mut corners = 0;
            let mut inset: f32 = 0.0;
            for (bit, dx, dy) in [
                (platform_api::Corners::TOP_LEFT, left, top),
                (platform_api::Corners::TOP_RIGHT, right, top),
                (platform_api::Corners::BOTTOM_LEFT, left, bottom),
                (platform_api::Corners::BOTTOM_RIGHT, right, bottom),
            ] {
                if dx <= near && dy <= near {
                    corners |= bit;
                    inset = inset.max(dx.max(dy));
                }
            }
            if corners != 0 {
                return render_api::ImageCorners {
                    radius: (radius - inset).max(0.0),
                    which: corners,
                };
            }
        }
        render_api::ImageCorners::NONE
    }

    /// What floats over the pages (each a rect with its corners' radius; physical): the
    /// bar's window or the resources' pills, the notifications, the tooltip. The mouse there
    /// is the app's.
    pub(in crate::workbench) fn floating_over_pages(&self) -> Vec<(kernel::Rect, f32)> {
        self.floating_shapes().collect()
    }

    /// Whether something floats over the pages at `p` ([`Self::floating_over_pages`]):
    /// nothing gathered (asked at each move of the mouse).
    pub fn floats_over_pages_at(&self, p: kernel::Point) -> bool {
        self.floating_shapes().any(|(r, _)| r.contains(p))
    }

    /// What floats over the pages, walked.
    pub(super) fn floating_shapes(&self) -> impl Iterator<Item = (kernel::Rect, f32)> + '_ {
        let toasts = self.toasts.bounds().map(|r| (r, ui_workbench::ds::radius::LG * self.scale));
        let shapes = self.status_popover.shapes().iter().chain(self.resource_pills.shapes());
        shapes.copied().chain(toasts).chain(self.tooltips.areas().iter().copied())
    }

    /// What floats over the pages, cut out of the system's (shows through them); nothing
    /// where they can't have holes.
    pub fn page_holes(&self) -> Vec<(kernel::Rect, f32)> {
        if !self.page_holes_ok {
            return Vec::new();
        }
        self.floating_over_pages()
    }

    /// Whether the pages can have holes ([`Self::page_holes`]): the window says.
    pub fn set_page_holes(&mut self, ok: bool) {
        self.page_holes_ok = ok;
    }

    /// The pictures drawn in place of the pages a window is open over (page id, picture),
    /// for the next frames: drawn under the windows, where their pages were.
    /// …and the popups over the pages the app draws (page id, image, where in the page).
    pub fn set_page_pictures(
        &mut self,
        pictures: &[(u128, render_api::ImageData)],
        popups: &[PagePopup],
    ) {
        self.page_pictures.clear();
        self.page_pictures.extend(pictures.iter().cloned());
        self.page_popups.clear();
        self.page_popups.extend(popups.iter().cloned());
    }

    /// The accessibility trees of the pages the app draws, put under each page as it
    /// paints (while a screen reader runs).
    pub fn set_page_access(&mut self, trees: Vec<(u128, platform_api::PageAccess)>) {
        self.page_access = trees;
    }

    /// The pages' trees let go (the screen reader stopped): nothing done when none is held
    /// (asked at every whole frame without one).
    pub fn clear_page_access(&mut self) {
        if !self.page_access.is_empty() {
            self.page_access = Vec::new();
        }
    }

    /// Page `id`'s accessibility tree put where it paints (`area`): a group for the page,
    /// its nodes under it as the page nests them.
    pub(super) fn describe_page(&self, id: u128, area: kernel::Rect) {
        use ui_kit::access::{self, Described, Role};
        let Some((_, tree)) = self.page_access.iter().find(|(page, _)| *page == id) else {
            return;
        };
        let Some(_page) = access::open(|| Described::new(Role::Group, "", area)) else { return };
        let nodes = tree.nodes.iter().map(|node| {
            let bounds = node.bounds.offset(area.origin);
            let mut described = Described::new(node.role, node.name.clone(), bounds)
                .state(node.state)
                .key(node.id as u64);
            if let Some(value) = &node.value {
                described = described.value(value.clone());
            }
            if let Some(level) = node.level {
                described = described.level(level.saturating_sub(1));
            }
            (node.id, node.parent, described)
        });
        access::nested(nodes);
    }

    /// The pictures of the pages a window is open over, where those pages stand — only of
    /// the pages seen now (the pictures are from the last frame's sync, before the views
    /// changed: a page whose tab was just left isn't drawn over the new one). The views'
    /// pages walked, nothing gathered (their sights are made once a frame, for the sync).
    pub(in crate::workbench) fn paint_page_pictures(&self, scene: &mut Scene) {
        if self.page_pictures.is_empty() && self.page_popups.is_empty() {
            return;
        }
        let pinned = self.pinned_over_pages();
        for (mut page, seen) in self.views_pages() {
            page.area = self.above_pinned(page.area, &pinned);
            if !seen || page.area.size.width <= 0.0 || page.area.size.height <= 0.0 {
                continue;
            }
            if ui_kit::access::recording() {
                self.describe_page(page.id, page.area);
            }
            if let Some((_, picture)) = self.page_pictures.iter().find(|(id, _)| *id == page.id)
                // A live one (a page the app draws) has its frames' size, the page's.
                && (picture.is_live() || fits(picture, page.area))
            {
                // Rounded as the card it's in (as the system's page is told to be).
                let corners = self.page_corners(page.area);
                scene.push_layer(Some(page.area)).image_rounded(picture, page.area, corners);
            }
            // Its popup over it, where the page puts it: past its edges too (a list opened
            // near the bottom of a short view goes below it), within the window.
            for popup in self.page_popups.iter().filter(|popup| popup.page == page.id) {
                scene.push_layer(None).image(&popup.image, popup.at.offset(page.area.origin));
            }
        }
    }
}
