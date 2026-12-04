//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for RelationsView {
    fn pointer_down(&mut self, p: Point, clicks: u32, _mods: PressMods) -> Option<ViewerAction> {
        let hit = self.hit(p);
        // A popover closes at a click outside it (as the app's popovers do); the click
        // goes on.
        if !hit.is_some_and(Hit::in_popover) {
            self.popover = None;
        }
        // The filter (its caret put): it has the keys; any other press takes them back.
        if self.with_controls(|c, parts| c.press(parts, p, clicks)).is_some() {
            return None;
        }
        // The second click of a double click: the card the first one centered opens.
        if clicks >= 2
            && let Some(t) = self.clicked.take()
        {
            self.view.press = None;
            return self.open(t);
        }
        if hit.and_then(Hit::table).is_none() {
            self.clicked = None;
        }
        // Over the list, a bar or a popover: its buttons act at release, the diagram
        // doesn't pan.
        if hit.is_some_and(|h| !h.in_diagram()) {
            self.view.press(p);
            self.view.moved = false;
            return None;
        }
        self.view.press(p);
        None
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        // The filter's ×: what it does.
        if self.filter_shown && Control::cursor(&self.filter, p) == Some(ViewerCursor::Pointer) {
            return Some(Tip::new(self.filter.area(), t("relations.tip_clear")));
        }
        let under = self.hit(p)?;
        self.tips
            .iter()
            .rev()
            .find(|(hit, tip)| *hit == under && tip.anchor.contains(p))
            .map(|(_, tip)| tip.clone())
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        match self.hit(p)? {
            Hit::Field => Some(ViewerCursor::Text),
            Hit::Bar | Hit::Popover | Hit::List => None,
            _ => Some(ViewerCursor::Pointer),
        }
    }

    /// Its hover says when what it shows changed.
    fn hover_tells_changes(&self) -> bool {
        true
    }
}

impl ui_components::Selecting for RelationsView {
    fn select_all(&mut self) -> bool {
        self.with_controls(|c, parts| c.command(parts, "select_all")).is_some()
    }
}

impl ui_components::Zoomable for RelationsView {
    fn zoom(&mut self, factor: f32, at: Point) -> bool {
        self.view.zoom_at(factor, at, (ZOOM_MIN, ZOOM_MAX))
    }

    fn zoom_level(&self) -> Option<f32> {
        Some(self.view.zoom)
    }

    fn reset_zoom(&mut self) -> bool {
        self.view.reset_zoom(ZOOM_MIN, ZOOM_MAX)
    }
}

impl ui_components::Upkeep for RelationsView {
    fn is_loading(&self) -> bool {
        self.busy()
    }
}

impl ui_components::InTab for RelationsView {
    /// Its source's color (its own, else its folder's).
    fn accent(&self, palette: &ui_components::Palette) -> Option<kernel::Rgba> {
        let color = self.request.as_ref()?.access.color()?;
        ui_components::tag_colors::named(&color.name(), palette)
    }

    fn status(&self) -> Option<String> {
        self.graph.as_ref()?;
        Some(tr!(
            "relations.status",
            tables = self.shown.tables.len(),
            links = self.shown.links.len()
        ))
    }
}

impl ui_components::TextEditing for RelationsView {
    fn wants_text(&self) -> bool {
        self.typing()
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, ui_components::KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: ui_components::KeyReach) -> bool {
        // The filter's keys while it has them.
        if self.typing() {
            return self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
        }
        match key {
            // Esc: the popover closed, then the line let go.
            ViewerKey::Escape => self.close_popover() || self.edge.take().is_some(),
            // Tab (⇧: back) goes through the selected table's lines; Enter opens the
            // popover of the one selected.
            ViewerKey::Tab => self.cycle_edges(reach.extend),
            ViewerKey::Enter => match self.selected_edge() {
                Some(_) if self.popover.is_some() => false,
                Some(_) => {
                    let key = self.edge.clone();
                    let link = key.and_then(|k| k.find(&self.drawn));
                    link.is_some_and(|l| self.open_edge(l, None))
                }
                None => false,
            },
            _ => false,
        }
    }
}
