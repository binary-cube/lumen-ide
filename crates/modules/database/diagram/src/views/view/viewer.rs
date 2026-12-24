//! The view as the app sees it (`Viewer`): its data, the poll, the commands, the mouse,
//! the keys, the status, the paint.

use super::*;
mod capabilities;

impl Viewer for RelationsView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(request) = data.downcast_ref::<DiagramRequest>() else { return };
        self._watch = request.events.as_ref().map(|events| {
            let (flag, wake, id) =
                (Arc::clone(&self.changed), self.wake(), request.access.source());
            events.subscribe(move |e: &database::events::DataChanged| {
                if e.source == id && e.structure {
                    flag.store(true, Ordering::Release);
                    wake();
                }
            })
        });
        self.request = Some(request.clone());
        self.graph = None;
        self.history.clear();
        self.refit = true;
        self.read();
    }

    fn poll(&mut self) -> bool {
        let mut changed = false;
        if self.changed.swap(false, Ordering::AcqRel) {
            self.read();
            changed = true;
        }
        self.schema.drain();
        // Its progress is drawn as it goes.
        changed |= self.schema.model().reading();
        if self.read_seen.changed(self.schema.model().read.stamp())
            && let Some(answer) = self.schema.model().read.get().as_ref().and_then(Handoff::take)
        {
            changed = true;
            match answer {
                Some(Ok(read)) => self.show_read(read),
                Some(Err(e)) => self.error = Some(e),
                // The reader stopped without an answer.
                None => {}
            }
        }
        if self.laid_seen.changed(self.schema.model().laid.stamp())
            && let Some((shown, graph, layout)) =
                self.schema.model().laid.get().as_ref().and_then(Handoff::take)
        {
            self.take_layout(shown, graph, layout);
            changed = true;
        }
        changed
    }

    fn command(&mut self, id: &str) -> bool {
        // The search has the keys: the app's editing commands are its (⌘A, ⌘Z, ⌘⇧Z, ⌘X).
        if self.with_controls(|c, parts| c.command(parts, id)).is_some() {
            return true;
        }
        match id {
            "fit" => {
                self.view.fit_pending = true;
                true
            }
            "back" => self.back(),
            "find" => {
                self.with_controls(|c, parts| c.focus(parts, Some(FILTER)));
                self.filter.input.select_all();
                true
            }
            "refresh" => {
                self.read();
                true
            }
            "all" => {
                self.show_all();
                true
            }
            "found" => {
                self.toggle_list();
                true
            }
            // A line by the column it starts from (`table.column`): selected, its popover
            // open.
            id if id.starts_with("edge:") => self.open_edge_named(&id["edge:".len()..]),
            id if id.starts_with("kinds:") => match RelationKinds::parse(&id["kinds:".len()..]) {
                Some(kinds) => {
                    self.show_kinds(kinds);
                    true
                }
                None => false,
            },
            // A table by its name (`schema.name` or `name`): its neighbors, or it selected.
            id if id.starts_with("focus-table:") || id.starts_with("select-table:") => {
                self.table_named(id)
            }
            id => {
                let Some((what, t)) = id.split_once(':') else { return false };
                let Ok(t) = t.parse::<usize>() else { return false };
                self.table_command(what, t)
            }
        }
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.pending.take()
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        if self.list_open
            && self.hits.iter().any(|(r, h)| *h == Hit::List && r.contains(self.pointer))
        {
            self.list_scroll = (self.list_scroll + dy / self.view.scale.max(1.0)).max(0.0);
            return true;
        }
        self.view.scroll(dx, dy);
        true
    }

    fn drag(&mut self, p: Point) -> bool {
        if let Some((_, moved)) = self.with_controls(|c, parts| c.drag(parts, p)) {
            return moved;
        }
        // Pressed on the list or a control: no pan.
        let at = self.view.press.and_then(|at| self.hit(at));
        if at.is_some_and(|h| !h.in_diagram()) {
            return false;
        }
        self.view.drag(p)
    }

    fn release(&mut self) -> bool {
        if self.with_controls(|c, parts| c.release(parts)).is_some() {
            return false;
        }
        match self.view.release() {
            Release::None => false,
            Release::Panned => {
                self.clicked = None;
                true
            }
            Release::Click(at) => {
                let Some(hit) = self.hit(at) else {
                    // On nothing: the line selected let go.
                    return self.edge.take().is_some();
                };
                self.activate(hit, at);
                true
            }
        }
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        self.menu_on = None;
        let t = self.hit(p).and_then(Hit::table)?;
        self.menu_on = Some(t);
        Some(self.card_menu(t))
    }

    /// The table its menu was opened on, by its qualified name (plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let tables = self.graph.as_ref().map(|g| &g.tables);
        let table = self.menu_on.and_then(|t| tables?.get(t));
        let target =
            |t: &database::diagram::GraphTable| crate::table_target(t.structure.table.to_string());
        table.map(target).into_iter().collect()
    }

    fn hover(&mut self, p: Point) -> bool {
        self.pointer = p;
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        changed | self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.waker.set(ctx.waker.as_ref());
        // Only what's drawn now can be pressed.
        self.filter_shown = false;
        self.paint_view(ctx.lend());
        ui_components::Frames { loading: self.busy(), ..ui_components::Frames::default() }
            .ask(ctx.scene, "database-diagram");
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

impl RelationsView {
    /// A line by the column it starts from (`table.column`): selected, its popover open.
    fn open_edge_named(&mut self, rest: &str) -> bool {
        let Some((table, column)) = rest.split_once('.') else {
            return false;
        };
        let graph = Arc::clone(&self.drawn);
        let link = graph.links.iter().position(|l| {
            graph.tables.get(l.from).is_some_and(|t| t.table().name == table)
                && l.columns.first().is_some_and(|c| c.eq_ignore_ascii_case(column))
        });
        link.is_some_and(|l| self.open_edge(l, None))
    }

    /// A table by its name (`focus-table:` / `select-table:`, then `schema.name` or `name`):
    /// its neighbors, or it selected.
    fn table_named(&mut self, id: &str) -> bool {
        let (what, name) = id.split_once(':').unwrap_or_default();
        let table = match name.split_once('.') {
            Some((schema, name)) => TableRef::in_schema(schema, name),
            None => TableRef::new(name),
        };
        let Some(t) = self.graph.as_ref().and_then(|g| g.find(&table)) else {
            return false;
        };
        if what == "focus-table" {
            self.show_neighbors(t, self.depth);
        } else {
            self.select(t);
        }
        true
    }

    /// Table `t`'s command `what`: opened, its neighbors, selected, the neighbors' depth, a
    /// relation decided or undone, its name copied.
    fn table_command(&mut self, what: &str, t: usize) -> bool {
        match what {
            "open" => {
                self.pending = self.open(t);
                self.pending.is_some()
            }
            "neighbors" => {
                self.show_neighbors(t, self.depth);
                true
            }
            "select" => {
                self.select(t);
                true
            }
            "depth" => match self.focus {
                Some(f) => {
                    self.show_neighbors(f, t.clamp(1, 3));
                    true
                }
                None => false,
            },
            "accept" => self.accept(t, true),
            "ignore" => self.accept(t, false),
            "unaccept" => self.undo_decision(t, true),
            "unignore" => self.undo_decision(t, false),
            "copy" => {
                let Some(name) = self
                    .graph
                    .as_ref()
                    .and_then(|g| g.tables.get(t))
                    .map(|t| t.table().to_string())
                else {
                    return false;
                };
                self.pending = Some(ViewerAction::Request(AppRequest::CopyText(name)));
                true
            }
            _ => false,
        }
    }
}
