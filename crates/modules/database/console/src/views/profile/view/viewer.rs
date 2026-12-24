//! The profile as a view: what it reacts to.

use super::frame::{FILTER, SPLITTER};
use super::*;
mod capabilities;

impl Viewer for ProfileView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        ui_components::Given::of(data)
            .on(|data: &ProfileTabData| {
                // Made again for that profile, the project's sizes kept.
                let sizes = self.sizes.take();
                *self = Self::of(data.clone());
                if let Some(sizes) = sizes {
                    self.take_sizes(sizes);
                }
            })
            .on(|sizes: &workbench_model::LayoutSizes| self.take_sizes(sizes.clone()));
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn poll(&mut self) -> bool {
        let mut changed = self.refresh();
        self.read.drain();
        let exported = if self.exported_seen.changed(self.read.model().exported.stamp()) {
            self.read.model().exported.get().as_ref().and_then(reactive::Handoff::take)
        } else {
            None
        };
        {
            if let Some(result) = exported {
                self.notifications.push(match result {
                    Ok(path) => Notification::success(i18n::tr!(
                        "profile.view.exported",
                        path = path.display().to_string().as_str()
                    )),
                    Err(why) => Notification::error(i18n::tr!(
                        "profile.view.export_failed",
                        why = why.as_str()
                    )),
                });
                changed = true;
            }
        }
        changed
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press(p, 1)
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        match self.with_controls(|c, parts| c.press(parts, p, clicks)) {
            // The splitter: twice, the panel's width back to its own.
            Some((SPLITTER, _)) => {
                if clicks == 2 {
                    self.with_controls(|c, parts| c.release(parts));
                    self.panel_w = layout::PANEL_W;
                    if let Some(sizes) = &self.sizes {
                        sizes.remove(PANEL_SIZE);
                    }
                }
                return None;
            }
            // The filter: its caret put (it has the keys), its × emptying it.
            Some((FILTER, _)) => return None,
            // A side panel: its scrollbar's thumb held, or what its list says of the press
            // (the filter lets the keys go).
            Some(_) => {
                self.typing = false;
                if let Some(hit) = self.finding_pressed.take() {
                    self.press_finding(hit);
                }
                if let Some(hit) = self.detail_pressed.take() {
                    self.press_detail(hit);
                }
                return self.action.take();
            }
            None => {}
        }
        if let Some(hit) = self.hit_at(p) {
            if hit != Hit::Filter {
                self.typing = false;
            }
            self.press_hit(hit);
            return self.action.take();
        }
        self.typing = false;
        if let Some(compare) = self.compare.as_mut() {
            match compare.press(p, clicks) {
                Some(CompareEvent::Close) => self.compare = None,
                Some(CompareEvent::Swap) => {
                    self.compare = self.compare.take().map(CompareView::swapped);
                }
                Some(CompareEvent::Finding(i)) => {
                    // An index into the report's findings: the shown one's place.
                    if let Some(at) = self.read.model().shown.get().iter().position(|&f| f == i) {
                        self.choose_finding(at);
                    }
                }
                Some(CompareEvent::Step(node)) => self.select_node(Some(node)),
                None => {}
            }
            return self.action.take();
        }
        if self.body.contains(p) {
            match self.mode {
                ProfileMode::Graph => {
                    let (_, event) = self.graph.press(p, clicks, self.selected_node());
                    if let Some(event) = event {
                        self.graph_event(event);
                    }
                }
                ProfileMode::Flame => {
                    if let Some(node) = self.flame.press(p) {
                        self.select_node(Some(node));
                    }
                }
                ProfileMode::Tables => {
                    self.tables.press(p, clicks);
                    self.tables_chosen();
                }
                ProfileMode::Tree => {
                    self.table.press(p, clicks);
                    // A step chosen: its finding chosen too (or none).
                    self.follow_choice();
                }
            }
        }
        self.action.take()
    }

    fn drag(&mut self, p: Point) -> bool {
        let held = self.with_controls(|c, parts| c.drag(parts, p));
        if let (Some((SPLITTER, _)), Some(center)) = (held, self.split_at) {
            let w = ((self.bounds.max_x() - center) / self.scale.max(0.01)).max(layout::PANEL_MIN);
            if w != self.panel_w {
                self.panel_w = w;
                // The project's: every profile view of it (and the next session) as wide.
                if let Some(sizes) = &self.sizes {
                    sizes.set(PANEL_SIZE, w.round());
                }
                return true;
            }
            return false;
        }
        if let Some(compare) = self.compare.as_mut() {
            return compare.table.drag(p);
        }
        let body = match self.mode {
            ProfileMode::Graph => self.graph.drag(p),
            ProfileMode::Tables => self.tables.drag(p),
            _ => self.table.drag(p),
        };
        held.is_some_and(|(_, moved)| moved) || body
    }

    fn release(&mut self) -> bool {
        let graph = match self.mode {
            ProfileMode::Graph => match self.graph.release() {
                Some(event) => {
                    self.graph_event(event);
                    true
                }
                None => false,
            },
            _ => false,
        };
        let others =
            self.compare.as_mut().is_some_and(|c| c.table.release()) | self.tables.release();
        let parts = self.with_controls(|c, parts| c.release(parts));
        parts.is_some_and(|(_, changed)| changed) | self.table.release() | graph | others
    }

    fn hover(&mut self, p: Point) -> bool {
        let hit = self.hit_at(p);
        let mut changed = hit != self.hover;
        self.hover = hit;
        changed |= self.with_controls(|c, parts| c.hover(parts, Some(p)));
        let inside = self.body.contains(p);
        if let Some(compare) = self.compare.as_mut() {
            let over = inside || self.laid.panel.contains(p);
            let body = if over { compare.hover(p) } else { compare.leave() };
            return changed || body;
        }
        let body = match (self.mode, inside) {
            (ProfileMode::Graph, true) => self.graph.hover(p),
            (ProfileMode::Graph, false) => self.graph.leave(),
            (ProfileMode::Flame, true) => self.flame.hover(p),
            (ProfileMode::Flame, false) => self.flame.icicle.leave(),
            (ProfileMode::Tables, true) => self.tables.hover(p),
            (ProfileMode::Tables, false) => self.tables.leave(),
            (_, true) => self.table.hover(p),
            (_, false) => self.table.leave(),
        };
        changed || body
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        if let Some(compare) = self.compare.as_mut() {
            return compare.scroll(dx, dy);
        }
        // Over a side panel: its list's (never through it to the body under a drawer).
        if self.with_controls(|c, parts| c.scroll_hovered(parts, (dx, dy))).is_some() {
            return self.panel_scrolled;
        }
        match self.mode {
            ProfileMode::Graph => self.graph.scroll(dx, dy),
            ProfileMode::Flame => self.flame.scroll(dy),
            ProfileMode::Tables => self.tables.scroll(dx, dy),
            _ => self.table.scroll(dx, dy),
        }
    }

    fn take_menu(&mut self) -> Option<(Rect, Vec<ViewMenuEntry>)> {
        self.asked_menu.take()
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        if !self.body.contains(p) {
            return None;
        }
        let mut entries = Vec::new();
        if self.compare.is_some() {
            return Some(self.compare_menu(p));
        }
        match self.mode {
            ProfileMode::Graph => self.graph_menu(p, &mut entries),
            ProfileMode::Flame => self.flame_menu(p, &mut entries),
            ProfileMode::Tables => self.tables_menu(p, &mut entries),
            ProfileMode::Tree => {
                self.table.press(p, 1);
                self.follow_choice();
            }
        }
        if self.table.selected().is_some() && self.mode != ProfileMode::Tables {
            entries.push(
                ViewMenuEntry::item("plan.copy_row", i18n::t("console.plan_copy_row"))
                    .with_icon("copy"),
            );
        }
        push_common_rows(&mut entries);
        Some(entries)
    }

    fn key(&mut self, key: char) -> bool {
        if key == '*' {
            return self.table.char_key('*');
        }
        // The diagram's zoom: + / − and 0 (fit).
        if self.mode == ProfileMode::Graph {
            match key {
                '+' | '=' => return self.graph.zoom_by(1.25, None),
                '-' | '_' => return self.graph.zoom_by(0.8, None),
                '0' => {
                    let selected = self.selected_node();
                    self.graph.fit(selected);
                    return true;
                }
                _ => {}
            }
        }
        // Typing starts the filter (the part having the keys).
        self.with_controls(|c, parts| c.char_key(parts, key)).is_some()
    }

    fn command(&mut self, id: &str) -> bool {
        // The filter has the keys: the app's editing commands are its (⌘A, ⌘Z, ⌘X).
        if self.typing && self.with_controls(|c, parts| c.command(parts, id)).is_some() {
            return true;
        }
        match id {
            "profile.next_problem" | "next_problem" => return self.next_problem(true),
            "profile.prev_problem" | "prev_problem" => return self.next_problem(false),
            "profile.hottest" | "hottest" => return self.hottest(),
            "plan.copy" | "copy_text" => {
                if let Some(r) = self.report().cloned() {
                    self.copy(export::text(&r), "profile.view.copied_text");
                }
            }
            "copy" | "plan.copy_row" => {
                let list =
                    if self.mode == ProfileMode::Tables { &self.tables } else { &self.table };
                let Some(text) = list.selected().and_then(|s| list.row_text(s)) else {
                    return false;
                };
                self.action = Some(ViewerAction::Request(AppRequest::CopyText(text)));
            }
            "plan.expand_all" | "profile.expand_all" | "expand_all" => {
                self.table.set_all_open(true)
            }
            "plan.collapse_all" | "profile.collapse_all" | "collapse_all" => {
                self.table.set_all_open(false)
            }
            "profile.open_in_tab" | "open_in_tab" => self.open_in_tab(),
            "view_tree" => {
                self.set_mode(ProfileMode::Tree);
            }
            "view_graph" => {
                self.set_mode(ProfileMode::Graph);
            }
            "view_flame" => {
                self.set_mode(ProfileMode::Flame);
            }
            "view_tables" => {
                self.set_mode(ProfileMode::Tables);
            }
            "drawer" => self.drawer_open = !self.drawer_open,
            id => {
                return self
                    .part_command(id)
                    .or_else(|| self.argument_command(id))
                    .unwrap_or(false);
            }
        }
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn take_notifications(&mut self) -> Vec<Notification> {
        std::mem::take(&mut self.notifications)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn zoomable(&self) -> Option<&dyn ui_components::Zoomable> {
        Some(self)
    }

    fn zoomable_mut(&mut self) -> Option<&mut dyn ui_components::Zoomable> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

impl ProfileView {
    /// A command of one of the view's parts: the comparison, the tables, the graph, the flame
    /// graph, the export's menu. `None`: not one of theirs.
    fn part_command(&mut self, id: &str) -> Option<bool> {
        match id {
            "compare" => {
                let anchor = self
                    .hits
                    .iter()
                    .find(|(_, h, _)| *h == Hit::Compare)
                    .map(|(r, ..)| *r)
                    .unwrap_or_default();
                let items = self.compare_items();
                self.open_dropdown(anchor, items);
            }
            "compare.close" => return Some(self.close_compare()),
            "compare.swap" => {
                if self.compare.is_none() {
                    return Some(false);
                }
                self.compare = self.compare.take().map(CompareView::swapped);
            }
            "compare.copy" => {
                let Some(text) = self.compare.as_mut().map(CompareView::text) else {
                    return Some(false);
                };
                self.copy(text, "profile.compare.copied");
            }
            "tables.open" => self.open_chosen_table(false),
            "tables.structure" => self.open_chosen_table(true),
            "tables.copy_row" => {
                let Some(text) = self.tables.selected().and_then(|s| self.tables.row_text(s))
                else {
                    return Some(false);
                };
                self.action = Some(ViewerAction::Request(AppRequest::CopyText(text)));
            }
            "graph.fit" => {
                let selected = self.selected_node();
                self.graph.fit(selected);
            }
            "graph.center" => {
                let Some(node) = self.selected_node() else { return Some(false) };
                return Some(self.graph.center_on(node));
            }
            "graph.flow" => self.graph.turn(),
            "flame.back" => return Some(self.flame.icicle.back()),
            "flame.all" => return Some(self.flame.icicle.zoom_to(None)),
            "flame.zoom" => {
                let Some(node) = self.selected_node() else { return Some(false) };
                return Some(self.flame.icicle.zoom_to(Some(node.index())));
            }
            "export" => {
                let anchor = self
                    .hits
                    .iter()
                    .find(|(_, h, _)| *h == Hit::Export)
                    .map(|(r, ..)| *r)
                    .unwrap_or_default();
                let items = self.export_items();
                self.open_dropdown(anchor, items);
            }
            _ => return None,
        }
        Some(true)
    }

    /// A command carrying its argument after its prefix (a profile to compare with, an
    /// export's kind, a mode, a file picked, a finding, an insert, a rule ignored, a severity).
    /// `None`: not one of these.
    fn argument_command(&mut self, id: &str) -> Option<bool> {
        match id {
            id if id.starts_with("profile.compare:") => {
                let Some(other) =
                    database::profile::ProfileId::parse(&id["profile.compare:".len()..])
                else {
                    return Some(false);
                };
                return Some(self.compare_with(other));
            }
            id if id.starts_with("profile.export:") => {
                let Some(kind) = ExportKind::from_id(&id["profile.export:".len()..]) else {
                    return Some(false);
                };
                self.export(kind);
            }
            id if id.starts_with("profile.mode:") => {
                let mode =
                    ProfileMode::ALL.into_iter().find(|m| m.id() == &id["profile.mode:".len()..]);
                if !mode.is_some_and(|m| self.set_mode(m)) {
                    return Some(false);
                }
            }
            id if id.starts_with("picked-save:") => {
                self.write_json(PathBuf::from(&id["picked-save:".len()..]));
            }
            id if id.starts_with("finding:") => {
                let Ok(i) = id["finding:".len()..].parse::<usize>() else { return Some(false) };
                self.choose_finding(i);
            }
            id if id.starts_with("insert:") => {
                let Ok(i) = id["insert:".len()..].parse::<usize>() else { return Some(false) };
                self.insert(i);
            }
            id if id.starts_with("ignore:") => {
                let rule = id["ignore:".len()..].to_owned();
                if let Some(runner) = self.runner() {
                    runner.ignore_rule(&rule, true);
                }
            }
            id if id.starts_with("severity:") => {
                let l = Level::ALL
                    .into_iter()
                    .find(|l| format!("{l:?}").to_lowercase() == id["severity:".len()..]);
                self.read.send(ProfileMessage::Severity(l));
                self.read.drain();
            }
            _ => return None,
        }
        Some(true)
    }

    /// The comparison's menu (the step under the mouse chosen first): copy, swap, close.
    fn compare_menu(&mut self, p: Point) -> Vec<ViewMenuEntry> {
        let mut entries = Vec::new();
        if let Some(compare) = self.compare.as_mut()
            && let Some(CompareEvent::Step(node)) = compare.press(p, 1)
        {
            self.select_node(Some(node));
        }
        entries.push(
            ViewMenuEntry::item("compare.copy", i18n::t("profile.compare.copy")).with_icon("copy"),
        );
        entries.push(
            ViewMenuEntry::item("compare.swap", i18n::t("profile.compare.swap"))
                .with_icon("transpose"),
        );
        entries.push(
            ViewMenuEntry::item("compare.close", i18n::t("profile.compare.close")).with_icon("x"),
        );
        entries
    }

    /// The graph's rows (the step under the mouse chosen first): fit, center on the step
    /// chosen, the other flow.
    fn graph_menu(&mut self, p: Point, entries: &mut Vec<ViewMenuEntry>) {
        if let Some(node) = self.graph.node_at(p) {
            self.select_node(Some(node));
        }
        entries.push(
            ViewMenuEntry::item("graph.fit", i18n::t("profile.view.graph_fit"))
                .with_icon("maximize-2")
                .with_shortcut("0"),
        );
        if self.selected_node().is_some() {
            entries.push(
                ViewMenuEntry::item("graph.center", i18n::t("profile.view.graph_center"))
                    .with_icon("crosshair"),
            );
        }
        let flow = match self.graph.flow() {
            ui_components::diagram::Flow::Down => "profile.view.graph_flow_right",
            ui_components::diagram::Flow::Right => "profile.view.graph_flow_down",
        };
        entries.push(ViewMenuEntry::item("graph.flow", i18n::t(flow)).with_icon("rotate-ccw"));
        entries.push(ViewMenuEntry::Separator);
    }

    /// The flame graph's rows (the step under the mouse chosen first): zoom on it, back, all.
    fn flame_menu(&mut self, p: Point, entries: &mut Vec<ViewMenuEntry>) {
        if let Some(node) = self.flame.node_at(p) {
            self.select_node(Some(node));
        }
        if self.selected_node().is_some() {
            entries.push(
                ViewMenuEntry::item("flame.zoom", i18n::t("profile.view.flame_zoom"))
                    .with_icon("maximize-2"),
            );
        }
        if self.flame.icicle.focus().is_some() {
            entries.push(
                ViewMenuEntry::item("flame.back", i18n::t("profile.view.flame_back"))
                    .with_icon("arrow-left"),
            );
            entries.push(ViewMenuEntry::item("flame.all", i18n::t("profile.view.flame_all")));
        }
        entries.push(ViewMenuEntry::Separator);
    }

    /// The tables' rows (the table under the mouse chosen first): open it, its structure, copy
    /// its row.
    fn tables_menu(&mut self, p: Point, entries: &mut Vec<ViewMenuEntry>) {
        self.tables.press(p, 1);
        self.tables_chosen();
        if self.tables.selected().is_some() {
            entries.push(
                ViewMenuEntry::item("tables.open", i18n::t("profile.tables.open"))
                    .with_icon("table"),
            );
            entries.push(
                ViewMenuEntry::item("tables.structure", i18n::t("profile.tables.structure"))
                    .with_icon("column"),
            );
            entries.push(
                ViewMenuEntry::item("tables.copy_row", i18n::t("console.plan_copy_row"))
                    .with_icon("copy"),
            );
            entries.push(ViewMenuEntry::Separator);
        }
    }
}

/// The rows every mode's menu ends with: the export as text, the problems and the hottest
/// step, expanding and collapsing the plan.
fn push_common_rows(entries: &mut Vec<ViewMenuEntry>) {
    entries.push(
        ViewMenuEntry::item("profile.export:text", ExportKind::Text.label()).with_icon("clipboard"),
    );
    entries.push(ViewMenuEntry::Separator);
    entries.push(
        ViewMenuEntry::item("profile.next_problem", i18n::t("profile.view.next_problem"))
            .with_icon("alert")
            .with_shortcut("F2"),
    );
    entries.push(
        ViewMenuEntry::item("profile.prev_problem", i18n::t("profile.view.prev_problem"))
            .with_shortcut("⇧F2"),
    );
    entries.push(
        ViewMenuEntry::item("profile.hottest", i18n::t("profile.view.hottest"))
            .with_icon("flame")
            .with_shortcut("H"),
    );
    entries.push(ViewMenuEntry::Separator);
    entries.push(
        ViewMenuEntry::item("plan.expand_all", i18n::t("console.plan_expand_all"))
            .with_icon("chevrons-expand"),
    );
    entries.push(
        ViewMenuEntry::item("plan.collapse_all", i18n::t("console.plan_collapse_all"))
            .with_icon("chevrons-collapse"),
    );
}
