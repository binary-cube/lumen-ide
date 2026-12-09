//! The preview as a view (`Viewer`): its memory, the source followed, the paint, the mouse,
//! the selection, the source's line kept in step, the menu, the commands.

use super::*;
use ui_components::Selecting;
mod capabilities;
mod paint;

impl Viewer for MarkdownViewer {
    fn beside_text(&self) -> Option<&dyn ui_components::BesideText> {
        Some(self)
    }

    fn beside_text_mut(&mut self) -> Option<&mut dyn ui_components::BesideText> {
        Some(self)
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "markdown");
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        // Mostly across, over a code block wider than itself: that block scrolls.
        if dx.abs() > dy.abs()
            && let Some((block, _, m)) = self.hscroll_block()
        {
            let to = (m.offset + dx).clamp(0.0, (m.content - m.viewport).max(0.0));
            self.code_scroll.insert(block, to);
            return true;
        }
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll());
        self.scroll != before
    }

    fn drag(&mut self, p: Point) -> bool {
        // A bar's thumb held: the document, or a code block across.
        let before = self.scroll;
        if let Some((part, moved)) = self.with_controls(|c, parts| c.drag(parts, p)) {
            if part != DOCUMENT_BAR {
                return moved;
            }
            self.scroll = self.scroll.clamp(0.0, self.max_scroll());
            return self.scroll != before;
        }
        if let Some(sel) = &mut self.selecting {
            sel.last = p;
            // A press on a link or a diagram: followed unless the mouse moves away.
            if let Some((from, _)) = &sel.pending {
                let s = self.layout.as_ref().map_or(1.0, |l| l.scale);
                if (p.x - from.x).hypot(p.y - from.y) < 4.0 * s {
                    return false;
                }
                sel.pending = None;
            }
            return self.extend_to(p);
        }
        false
    }

    fn release(&mut self) -> bool {
        let released = self.with_controls(|c, parts| c.release(parts));
        if released == Some((DOCUMENT_BAR, true)) {
            return true;
        }
        self.edge_tick = None;
        if let Some(sel) = self.selecting.take() {
            if let Some((_, hit)) = sel.pending {
                self.selection = None;
                self.action = match hit {
                    Hit::Link(url) => self.open_link(&url),
                    Hit::Diagram(index) => self.open_diagram(index),
                    _ => None,
                };
            }
            if self.selection.is_some_and(|s| s.is_empty()) {
                self.selection = None;
            }
            return true;
        }
        released.is_some_and(|(_, changed)| changed)
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press_at(p, 1, ui_components::PressMods::default())
    }

    fn hover(&mut self, p: Point) -> bool {
        if !self.bounds.contains(p) {
            self.hover = None;
            return false;
        }
        let local = self.local(p);
        self.hover = Some(local);
        // The bars widen under it (what's lit below says the redraw).
        self.with_controls(|c, parts| c.hover(parts, Some(p)));
        self.hit_at(local).is_some() || self.copy_button().is_some_and(|(_, b)| b.contains(local))
    }

    /// The diagram its menu was opened on, its file's, by its place in the text (plan 108).
    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let diagram = |i: usize| crate::diagram_target(self.path.clone(), i);
        self.menu_diagram.map(diagram).into_iter().collect()
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        let local = self.local(p);
        let on_selection = self
            .selected()
            .is_some_and(|(a, b)| self.offset_at(local).is_some_and(|at| at > a && at < b));
        let diagram = self.layout.as_ref()?.diagrams.iter().position(|d| d.rect.contains(local));
        let Some(index) = diagram.filter(|_| !on_selection) else {
            self.menu_diagram = None;
            return Some(self.text_menu());
        };
        self.menu_diagram = Some(index);
        let mut menu = vec![
            ui_components::ViewMenuEntry::item("diagram.open", i18n::t("markdown.diagram_open"))
                .with_icon("maximize-2"),
            ui_components::ViewMenuEntry::Separator,
        ];
        menu.extend(view::menu());
        Some(menu)
    }

    fn command(&mut self, id: &str) -> bool {
        match id {
            "copy" | "markdown.copy" => {
                let Some(text) = self.selected_text() else { return false };
                self.action = Some(ViewerAction::Request(AppRequest::CopyText(text)));
                return true;
            }
            "markdown.copy_markdown" => {
                let Some((a, b)) = self.selected() else { return false };
                let layout = self.layout.as_ref();
                let Some(text) =
                    layout.and_then(|l| select::markdown(&l.runs, &self.source, (a, b)))
                else {
                    return false;
                };
                self.action = Some(ViewerAction::Request(AppRequest::CopyText(text)));
                return true;
            }
            "select_all" | "markdown.select_all" => return self.select_all(),
            _ => {}
        }
        // Opened larger: the one whose menu it was, else the first (asked by name).
        if id == "diagram.open" {
            self.action = self.open_diagram(self.menu_diagram.unwrap_or(0));
            return self.action.is_some();
        }
        let Some(index) = self.menu_diagram else { return false };
        if let Some(path) = id.strip_prefix("picked-save:") {
            let Some(export) = &mut self.export else { return false };
            let done = export.command(&format!("picked-save:{path}"));
            self.settle();
            return done;
        }
        let Some(request) = self.diagram_request(index) else { return false };
        let Some(palette) = &self.built_with else { return false };
        let look = mermaid::Look::of(palette);
        let mut export = view::for_preview(request, look);
        export.set_waker(self.waker.clone());
        let done = export.run(id);
        self.export = Some(export);
        self.settle();
        done
    }

    fn poll(&mut self) -> bool {
        let before = self.action.is_some();
        self.settle();
        self.action.is_some() != before
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.settle();
        self.action.take()
    }

    fn take_notifications(&mut self) -> Vec<workbench_model::Notification> {
        std::mem::take(&mut self.notifications)
    }

    fn file_view(&self) -> Option<&dyn ui_components::FileView> {
        Some(self)
    }

    fn file_view_mut(&mut self) -> Option<&mut dyn ui_components::FileView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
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
