//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ProfileView {
    fn pointer_down(&mut self, p: Point, clicks: u32, _mods: PressMods) -> Option<ViewerAction> {
        self.press(p, clicks)
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // Its parts' (the splitter's, a finding's card).
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        match self.hit_at(p) {
            Some(Hit::Filter) => return Some(ViewerCursor::Text),
            Some(Hit::Statement | Hit::Depth | Hit::Engine | Hit::RolledBack | Hit::Pill(_)) => {
                return None;
            }
            Some(_) => return Some(ViewerCursor::Pointer),
            None => {}
        }
        if let Some(compare) = &self.compare {
            if compare.is_over_button(p) {
                return Some(ViewerCursor::Pointer);
            }
            return compare.table.cursor_at(p);
        }
        match self.mode {
            ProfileMode::Graph => (self.graph.is_control(p) || self.graph.is_over_card(p))
                .then_some(ViewerCursor::Pointer),
            ProfileMode::Flame => {
                self.flame.tooltip_at(p).is_some().then_some(ViewerCursor::Pointer)
            }
            ProfileMode::Tables => self.tables.cursor_at(p),
            _ => self.table.cursor_at(p),
        }
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        if let Some((r, _, tip)) = self.hits.iter().rev().find(|(r, ..)| r.contains(p)) {
            return Some(Tip::new(*r, tip.clone()?));
        }
        if let Some(compare) = &self.compare {
            return compare.tooltip_at(p);
        }
        // A side panel's (a drawer's over the body: none of the body's through it).
        if let Some(tip) = self.controls.tooltip_at(p) {
            return Some(tip);
        }
        if self.body.contains(p) && !self.laid.panel.contains(p) {
            return match self.mode {
                ProfileMode::Graph => self.graph.tooltip_at(p),
                ProfileMode::Flame => self.flame.tooltip_at(p),
                ProfileMode::Tables => self.tables.tooltip_at(p),
                _ => self.table.tooltip_at(p),
            };
        }
        None
    }
}

impl ui_components::Selecting for ProfileView {
    fn selected_text(&self) -> Option<String> {
        if self.typing
            && let Some(selected) = Control::selected_text(&self.filter)
        {
            return Some(selected);
        }
        self.table.row_text(self.table.selected()?)
    }

    fn select_all(&mut self) -> bool {
        self.typing && self.with_controls(|c, parts| c.command(parts, "select_all")).is_some()
    }
}

impl ui_components::Zoomable for ProfileView {
    fn zoom(&mut self, factor: f32, at: Point) -> bool {
        self.mode == ProfileMode::Graph && self.graph.zoom_by(factor, Some(at))
    }

    fn zoom_level(&self) -> Option<f32> {
        (self.mode == ProfileMode::Graph).then_some(self.graph.view.zoom)
    }

    fn reset_zoom(&mut self) -> bool {
        self.mode == ProfileMode::Graph
            && self
                .graph
                .view
                .reset_zoom(crate::profile::graph::ZOOM_MIN, crate::profile::graph::ZOOM_MAX)
    }
}

impl ui_components::Upkeep for ProfileView {
    fn memory(&self) -> ViewMemory {
        ViewMemory { ram: std::mem::size_of_val(self.table.rows()) as u64, gpu: 0 }
    }

    fn is_animating(&self) -> bool {
        self.controls.is_animating()
    }
}

impl ui_components::InTab for ProfileView {
    fn crumbs(&self) -> Vec<String> {
        if !matches!(self.source(), Source::Tab) {
            return Vec::new();
        }
        vec![
            i18n::t("console.crumb_consoles"),
            self.source_name.clone(),
            self.console_name.clone(),
            i18n::t("profile.view.crumb"),
        ]
    }

    fn accent(&self, palette: &ui_components::Palette) -> Option<Rgba> {
        if !matches!(self.source(), Source::Tab) {
            return None;
        }
        ui_components::tag_colors::named(self.accent.as_deref()?, palette)
    }

    fn actions_view(&self) -> Option<&'static str> {
        Some(crate::profile::VIEW)
    }

    fn status(&self) -> Option<String> {
        let set = self.read.model().set.get().as_ref()?;
        let report = set.report.as_ref()?;
        Some(i18n::tr!(
            "console.plan_summary",
            count = report.profile.nodes.len(),
            time = millis(set.elapsed)
        ))
    }
}

impl ui_components::TextEditing for ProfileView {
    fn wants_text(&self) -> bool {
        self.typing
    }

    fn text_input(&mut self, text: &str) -> bool {
        if !self.typing {
            let mut chars = text.chars();
            return match (chars.next(), chars.next()) {
                (Some(c), None) => self.key(c),
                _ => false,
            };
        }
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // The filter's keys while it has them: what it doesn't use stays its own, but the
        // arrows and the pages, which give the keys back to the steps.
        if self.typing {
            let used = self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
            if used || self.typing {
                return true;
            }
        }
        if let Some(compare) = self.compare.as_mut() {
            if key == ViewerKey::Escape {
                self.compare = None;
                return true;
            }
            let used = compare.key(key);
            if let Some(node) = compare.table.selected().and_then(|r| compare.own_step(r))
                && Some(node) != self.selected_node()
            {
                self.select_node(Some(node));
            }
            return used;
        }
        if key == ViewerKey::Escape {
            if self.drawer_open && !self.laid.mode_wide {
                self.drawer_open = false;
                return true;
            }
            if !self.filter.text().is_empty() {
                self.set_filter("");
                return true;
            }
            return false;
        }
        match self.mode {
            ProfileMode::Graph => {
                let report = self.report().cloned();
                let selected = self.selected_node();
                match (key, selected, report) {
                    (ViewerKey::Enter, Some(node), _) => {
                        self.graph_event(GraphEvent::Toggle(node));
                        true
                    }
                    (_, None, Some(report)) => {
                        let first = report.profile.roots.first().copied();
                        self.select_node(first);
                        first.is_some()
                    }
                    (_, Some(node), Some(report)) => {
                        match GraphView::step_from((&report, node), (key, self.graph.flow())) {
                            Some(next) => {
                                self.select_node(Some(next));
                                true
                            }
                            None => false,
                        }
                    }
                    _ => false,
                }
            }
            ProfileMode::Tables => {
                let used = self.tables.key(key);
                if used {
                    self.tables_chosen();
                }
                used
            }
            ProfileMode::Flame => {
                let used = self.flame.key(key);
                let chosen = self.flame.selected();
                if chosen != self.selected_node() {
                    self.select_node(chosen);
                }
                used
            }
            _ => {
                let used = self.table.key(key);
                if used {
                    // The details follow the choice.
                    self.details_for = None;
                }
                used
            }
        }
    }

    fn paste(&mut self, text: &str) -> bool {
        self.typing && self.with_controls(|c, parts| c.paste(parts, text)).is_some()
    }
}
