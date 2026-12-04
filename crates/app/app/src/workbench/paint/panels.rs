//! The side panels and the top bar drawn, their cards' rounded corners.

use super::*;

impl Workbench {
    /// The side panels, each a card with its header and content (`paint_side_panel`).
    pub(super) fn paint_side_panels(
        &mut self,
        text: &mut TextSystem,
        scene: &mut Scene,
        keyboard_in_overlay: bool,
    ) {
        let mut sides = std::mem::take(&mut self.tools.sides);
        for side in &mut sides {
            let first = scene.layers().len();
            self.paint_side_panel(side, keyboard_in_overlay, (text, scene));
            // A dock opening (plan 111d): only the part shown.
            let dock = match side.dock {
                ui_workbench::Dock::Left => tools::reveal::Side::Left,
                ui_workbench::Dock::Bottom => tools::reveal::Side::Bottom,
                _ => tools::reveal::Side::Right,
            };
            if let Some(shown) = self.tools.reveal.clip(dock, side.bounds) {
                scene.clip_from(first, shown);
            }
        }
        self.tools.sides = sides;
    }

    /// A side panel: a card, the header the app draws for those asking (their icon and
    /// title from the registry, their buttons), then the panel.
    pub(super) fn paint_side_panel(
        &self,
        side: &mut SidePanel,
        keyboard_in_overlay: bool,
        (text, scene): (&mut TextSystem, &mut Scene),
    ) {
        let b = side.bounds;
        let line = self.scale.round().max(1.0);
        // At the bottom, a card as the bottom windows' (the terminal's background).
        let bottom = side.dock == ui_workbench::Dock::Bottom;
        let background =
            if bottom { self.palette.editor_background } else { self.palette.sidebar_background };
        // Effects shown behind the panels: the card lets them through, faintly (its content
        // drawn on it, its own background left to the card).
        let glass = self.chrome.decorations.glass.map(|g| g.panels);
        let background = background.with_alpha(glass.unwrap_or(1.0));
        let palette = self.chrome.decorations.glass_palette.as_ref().unwrap_or(&self.palette);
        scene.push_layer(None).quad(
            Quad::filled(b, background)
                .rounded((CARD_RADIUS * self.scale).round())
                .bordered(line, self.palette.card_border),
        );
        if let Some(buttons) = side.panel.header() {
            let tool = self.tool(side.id);
            let title = tool.map(|t| t.title()).unwrap_or_default();
            let icon = side.panel.header_icon().or_else(|| tool.map(|t| t.icon()));
            let icon = icon.map(|i| self.icons.id_or_file(i));
            // Consecutive buttons of one group together.
            let mut actions: Vec<Vec<PanelAction>> = buttons
                .chunk_by(|a, b| a.group == b.group)
                .map(|group| {
                    group
                        .iter()
                        .map(|b| PanelAction {
                            id: b.id,
                            icon: self.icons.id_or_file(b.icon),
                            lit: false,
                        })
                        .collect()
                })
                .collect();
            // A bottom panel sizes and hides as the bottom windows do: its own group, at the
            // end (half the height, all of it, hide).
            if bottom {
                use super::tools::windows::BottomSize;
                let now = self.tools.bottom_size;
                let full = if now == BottomSize::Full { "minimize-2" } else { "maximize-2" };
                let button =
                    |id, icon, lit| PanelAction { id, icon: self.icons.id_or_file(icon), lit };
                actions.push(vec![
                    button(
                        tools::side_panel::BOTTOM_HALF,
                        "view-split-down",
                        now == BottomSize::Half,
                    ),
                    button(tools::side_panel::BOTTOM_FULL, full, false),
                    button(super::window::menu::WINDOW_MORE, "more-vertical", false),
                    button(tools::side_panel::BOTTOM_HIDE, "minus", false),
                ]);
            } else {
                // The window's options ("⋮"), right before its own hide (or last).
                let more = PanelAction {
                    id: super::window::menu::WINDOW_MORE,
                    icon: self.icons.id_or_file("more-vertical"),
                    lit: false,
                };
                match actions.last_mut() {
                    Some(last) if last.last().is_some_and(|a| a.id == "hide") => {
                        last.insert(last.len() - 1, more);
                    }
                    _ => actions.push(vec![more]),
                }
            }
            let groups: Vec<&[PanelAction]> = actions.iter().map(Vec::as_slice).collect();
            let painter = Painter { text, scene, palette, icons: &self.icons };
            side.header.paint((icon, &title), &groups, painter);
        }
        {
            // Timed for a profile: the view's own paint only.
            let _busy = kernel::probe::time(side.id, "paint");
            side.panel.paint(ui_workbench::ViewerPaint {
                bounds: side.content,
                scale: self.scale,
                text,
                scene,
                palette,
                icons: &self.icons,
                focused: self.focus == Focus::Side(side.dock) && !keyboard_in_overlay,
                waker: self.waker.as_ref().map(|w| Arc::clone(&w.0)),
            });
        }
        self.round_card_corners(scene, b, side.content.min_y());
        if self.focus == Focus::Side(side.dock) && !keyboard_in_overlay {
            self.paint_keyed_card(scene, b);
        }
    }

    /// A card whose content has the keyboard: outlined, finely, in the theme's accent (the
    /// shared area ring), over its border.
    pub(in crate::workbench) fn paint_keyed_card(&self, scene: &mut Scene, card: Rect) {
        let ds = ui_workbench::ds::Ctx::new(&self.palette, self.scale);
        let radius = (CARD_RADIUS * self.scale).round();
        let layer = scene.push_layer(None);
        ui_workbench::ds::FocusRing::AREA.paint((layer, &ds), card, radius);
    }

    /// What a card's content drew past its rounded corners (a list's background filled to
    /// its square edges) cut back to the card's shape, and its border drawn again over it —
    /// for every card, whatever its content paints (the side panels, the bottom window, the
    /// editor's). From `from_y` down only (above it, the app's own header: nothing past the
    /// corners, and the window's tint behind them left as it is).
    ///
    /// The renderers clip to rectangles; the corners are cut by a ring of the window's
    /// background around the card whose inner edge is exactly the card's rounded outline
    /// (a quad `r` larger on each side, of radius `2r`, with an `r` wide border), clipped to
    /// the card: only what lies outside the outline, in the corners, is covered.
    pub(in crate::workbench) fn round_card_corners(
        &self,
        scene: &mut Scene,
        card: Rect,
        from_y: f32,
    ) {
        let radius = (CARD_RADIUS * self.scale).round();
        if radius <= 0.0 || card.size.width <= 0.0 || card.size.height <= 0.0 {
            return;
        }
        let top = from_y.clamp(card.min_y(), card.max_y());
        let clip = Rect::new((card.min_x(), top), (card.size.width, card.max_y() - top));
        if clip.size.height <= 0.0 {
            return;
        }
        let line = self.scale.round().max(1.0);
        let ring = Rect::new(
            (card.min_x() - radius, card.min_y() - radius),
            (card.size.width + 2.0 * radius, card.size.height + 2.0 * radius),
        );
        let layer = scene.push_layer(Some(clip));
        layer.quad(
            Quad::filled(ring, kernel::Rgba::TRANSPARENT)
                .rounded(2.0 * radius)
                .bordered(radius, self.palette.window_background),
        );
        layer.quad(
            Quad::filled(card, kernel::Rgba::TRANSPARENT)
                .rounded(radius)
                .bordered(line, self.palette.card_border),
        );
    }

    /// The top bar: the project, the branch, the registered buttons and the window's
    /// controls; full screen, only as far as it's revealed.
    pub(super) fn paint_top_bar(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        let current = self.current_project();
        let menu_open = self.home.projects_menu.is_open();
        // Its buttons on the right, as registered (search, settings, on top): a switch's
        // state is its command's.
        let actions: Vec<ui_workbench::TopBarAction> = self
            .docked(ui_workbench::Dock::Top)
            .iter()
            .map(|t| ui_workbench::TopBarAction {
                id: t.id(),
                icon: self.icons.id_or_file(t.icon()),
                group: t.group(),
                on: self.tool_switched(t.as_ref()),
            })
            .collect();
        // What the modules say of this window's project (its shortcut).
        let badge = self
            .project_windows
            .iter()
            .find(|p| p.current)
            .and_then(|own| self.support.top_bar_badges.iter().find_map(|b| b.badge(own)));
        let shown = badge.as_ref().map(|b| b.text.clone());
        self.chrome.badge = badge;
        let model = TopBarModel {
            project: current.as_ref().map(|c| c.name.as_str()),
            branch: self.chrome.project_label.as_deref(),
            branch_button: self.branch_action().is_some(),
            badge: shown.as_deref(),
            // Full screen, the system's window buttons are gone (macOS).
            left_inset: if self.chrome.full_screen { 0.0 } else { self.chrome.titlebar_inset },
            controls: self.chrome.window_controls,
            full_screen: self.chrome.full_screen,
            maximize_hovered: self.chrome.maximize_hovered,
            actions: &actions,
            menu: self.menu_button_shown().then(|| self.menu_drawer_open()),
        };
        // Hidden (full screen): it slides down over the content as far as it's shown, and
        // isn't drawn (nor clicked: above the window) while it's gone.
        let shown =
            if self.chrome.top_bar_hides() { self.chrome.top_bar_reveal.value() } else { 1.0 };
        if self.chrome.top_bar_hides() {
            let h = TopBar::height(self.scale);
            let top = (-h * (1.0 - shown)).round();
            self.chrome
                .top_bar
                .set_bounds(Rect::new((0.0, top), (self.size.width as f32, h)), self.scale);
        }
        if shown > 0.0 {
            self.chrome.top_bar.paint(
                model,
                menu_open,
                Painter { text, scene, palette: &self.palette, icons: &self.icons },
            );
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/workbench/paint/panels.rs"]
mod tests;
