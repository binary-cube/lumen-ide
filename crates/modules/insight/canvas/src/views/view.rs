//! The canvas as a view: what it reacts to (clicks, drags, keys, scrolling, zoom) and what it shows
//! each frame.

use crate::*;
use ui_components::KeyReach;
use ui_components::control::Control;
mod capabilities;
mod paint;

impl Viewer for Canvas {
    /// Its dots reach the breadcrumb: no band of the editor's background above them.
    fn reaches_bar(&self) -> bool {
        true
    }

    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        ui_components::Given::of(data)
            // Opened (again): the project as it is now, centered on the active file.
            .on(|start: &CanvasStart| {
                self.builder.set_queries(Arc::clone(&start.queries));
                if let Some((path, line)) = start.focus.clone() {
                    self.builder.request(path, line);
                }
            })
            .on(|graph: &Arc<DepGraph>| self.show(Arc::clone(graph)));
    }

    fn poll(&mut self) -> bool {
        // The edit applied meanwhile: built again with the new code.
        if let Some((path, line)) = self.rebuild.take() {
            self.builder.request(path, line);
        }
        match self.builder.poll() {
            Some(graph) => {
                self.show(graph);
                true
            }
            None => false,
        }
    }

    fn command(&mut self, id: &str) -> bool {
        if let Some(used) = self.action(id) {
            return used;
        }
        // ⌘A in search: selects all text.
        if self.with_controls(|c, parts| c.command(parts, id)).is_some() {
            return true;
        }
        // `edit`: editing the selected declaration (like a click in its code).
        if id == "edit"
            && let (Some(graph), Some(i)) = (self.graph.clone(), self.selected)
        {
            let f = &graph.files[graph.focus];
            let s = &f.symbols[i];
            self.editing = Some(edit::CodeEdit::new((i, f.absolute.clone()), (s.line, &s.code)));
            self.relayout();
            return true;
        }
        if id != "search" || self.graph.is_none() {
            return false;
        }
        self.finish_edit();
        self.search = Some(search::Search::default());
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        let action = self.pending.take();
        // An edit: once the app applied it, the graph is built again there.
        if let Some(ViewerAction::Replace { path, lines, .. }) = &action {
            self.rebuild = Some((path.clone(), Some(*lines.start())));
        }
        action
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        ui_components::Frames { loading: self.builder.is_building(), ..Default::default() }
            .ask(ctx.scene, "canvas");
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        let k = self.zoom * self.scale;
        self.pan = Point::new(self.pan.x + dx / k, self.pan.y + dy / k);
        true
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press = Some(p);
        let graph = self.graph.clone()?;
        let hit = self.hit(p);
        // A click outside the search closes it; outside the edited code, it ends editing.
        if self.search.is_some() && !matches!(hit, Some(Hit::SearchField | Hit::SearchResult(_))) {
            self.search = None;
        }
        if self.editing.is_some() && hit != Some(Hit::Edit) {
            self.finish_edit();
            if let Some(action) = self.pending.take() {
                self.press = None;
                return Some(action);
            }
        }
        let hit = hit?;
        self.press = None;
        self.clicked((hit, p), &graph)
    }

    fn drag(&mut self, p: Point) -> bool {
        // A selection being made in the search's field.
        if self.controls.held() {
            return self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved);
        }
        if let Some((kind, from, moved)) = &mut self.moving {
            let k = self.zoom * self.scale;
            let (dx, dy) = ((p.x - from.x) / k, (p.y - from.y) / k);
            if !*moved && dx.hypot(dy) * k < 3.0 {
                return false;
            }
            *moved = true;
            *from = p;
            let kind = *kind;
            let offset = self.offsets.entry(kind).or_insert(Point::new(0.0, 0.0));
            *offset = Point::new(offset.x + dx, offset.y + dy);
            // Only this card and its edge ends move (no full relayout per mouse move).
            if let Some(layout) = &mut self.layout {
                layout.shift(&HashMap::from([(kind, Point::new(dx, dy))]));
            }
            return true;
        }
        let Some(from) = self.press else { return false };
        let k = self.zoom * self.scale;
        self.pan = Point::new(self.pan.x - (p.x - from.x) / k, self.pan.y - (p.y - from.y) / k);
        self.press = Some(p);
        true
    }

    fn release(&mut self) -> bool {
        if self.with_controls(|c, parts| c.release(parts)).is_some() {
            return true;
        }
        // A click (without movement) on a declaration's code card selects it.
        if let Some((kind, _, moved)) = self.moving.take() {
            if !moved
                && let CardKind::Code { symbol } = kind
                && self.selected != Some(symbol)
            {
                self.selected = Some(symbol);
                self.relayout();
            }
            return true;
        }
        self.press.take().is_some()
    }

    fn hover(&mut self, p: Point) -> bool {
        // A redraw only when what's under the mouse changed.
        let now = self.hit(p);
        // Its × lit under the mouse.
        let clear = self.search.as_mut().is_some_and(|s| Control::hover(&mut s.field, Some(p)));
        clear || std::mem::replace(&mut self.hover, now.clone()) != now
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

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }
}

impl Canvas {
    /// What a click on `hit` at `p` does.
    fn clicked(&mut self, (hit, p): (Hit, Point), graph: &DepGraph) -> Option<ViewerAction> {
        match hit {
            Hit::Card(kind) => {
                self.moving = Some((kind, p, false));
                None
            }
            Hit::Edit => {
                self.edit_at(p, graph);
                None
            }
            // Closed: it opens. Open: its field's press (the caret put, a selection begun,
            // × emptying it).
            Hit::SearchField => {
                if self.search.is_none() {
                    self.search = Some(search::Search::default());
                    return None;
                }
                let clicks = self.clicks.max(1);
                self.with_controls(|c, parts| c.press(parts, p, clicks));
                None
            }
            Hit::SearchResult(i) => {
                let entry = self.search.as_ref().and_then(|s| s.results.get(i).copied());
                self.search = None;
                entry.and_then(|e| self.jump(e))
            }
            Hit::Mode(mode) => {
                self.mode = mode;
                self.relayout();
                self.fit_pending = true;
                None
            }
            Hit::ZoomIn => {
                self.zoom_at(1.2, self.center());
                None
            }
            Hit::ZoomOut => {
                self.zoom_at(1.0 / 1.2, self.center());
                None
            }
            Hit::Fit => {
                self.fit();
                None
            }
            Hit::File(i) => {
                let path = graph.files[i].absolute.clone();
                self.builder.request(path, None);
                None
            }
            Hit::FocusHeader => Some(ViewerAction::Open(
                workbench_model::FileOpening::of(graph.files[graph.focus].absolute.clone())
                    .at(0, None),
            )),
            Hit::Symbol(i) => {
                self.selected = Some(i);
                self.relayout();
                None
            }
            Hit::Open { line } => Some(ViewerAction::Open(
                workbench_model::FileOpening::of(graph.files[graph.focus].absolute.clone())
                    .at(line, None),
            )),
        }
    }

    /// The selected symbol's code edited in place (begun at the first click), the click
    /// given to it.
    fn edit_at(&mut self, p: Point, graph: &DepGraph) {
        if self.editing.is_none()
            && let Some(i) = self.selected
        {
            let f = &graph.files[graph.focus];
            let s = &f.symbols[i];
            self.editing = Some(edit::CodeEdit::new((i, f.absolute.clone()), (s.line, &s.code)));
            self.relayout();
        }
        if let Some(edit) = &mut self.editing {
            edit.click(p);
        }
    }
}
