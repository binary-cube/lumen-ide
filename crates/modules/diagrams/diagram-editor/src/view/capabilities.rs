//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for DiagramView {
    fn status(&self) -> Option<String> {
        let d = self.diagram.as_ref()?;
        // Counted once per version and page (the bar asks at each of its builds).
        let shapes = match self.shapes.get() {
            Some((version, page, n)) if (version, page) == (d.version, self.page) => n,
            _ => {
                let n = d.doc.pages.get(self.page).map_or(0, |p| {
                    p.cells.iter().filter(|c| c.kind == diagram_model::CellKind::Vertex).count()
                });
                self.shapes.set(Some((d.version, self.page, n)));
                n
            }
        };
        Some(tr!("diagram_editor.status", pages = d.doc.pages.len() as i64, shapes = shapes as i64))
    }
}

impl ui_components::Pointing for DiagramView {
    /// A press: its parts first (the text edited in place; a press elsewhere ends it), then
    /// the bar, the panel, the quick bar, the palette, the page tabs (each done by the view),
    /// the sheet. Past the bar, the number typed is let go; past the palette, its search.
    fn pointer_down(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        let pressed = self.with_controls(|c, parts| {
            let pressed = c.press_with(parts, (p, clicks, mods));
            // A zone's press is beside every field: the text edited in place ends.
            if pressed.is_some_and(|(part, _)| part >= parts::BAR) {
                c.focus(parts, None);
            }
            pressed
        });
        let action = self.press_part(pressed.map(|(part, _)| part), (p, clicks, mods));
        // What the press opened or closed (a field, a text) has the keys from now.
        self.sync_focus();
        action
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // The page tabs, the quick bar's buttons: the hand.
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        if self.arrow_at(p).is_some() || self.outline_at(p).is_some() {
            return Some(ViewerCursor::Pointer);
        }
        use crate::edit::Handle;
        match self.handle_at(p)? {
            Handle::E | Handle::W => Some(ViewerCursor::ResizeHorizontal),
            Handle::N | Handle::S => Some(ViewerCursor::ResizeVertical),
            _ => Some(ViewerCursor::Pointer),
        }
    }

    /// A palette's shape: its name; a button of the bar or of the quick bar: what it does.
    fn tooltip_at(&self, p: Point) -> Option<ui_components::tooltip::Tip> {
        self.controls.tooltip_at(p)
    }
}

impl ui_components::Selecting for DiagramView {
    /// The field with the keys: its selection, or nothing (never the cells under it); with
    /// none open, the cells chosen.
    fn selected_text(&self) -> Option<String> {
        if !self.wants_text() {
            return self.copy_chosen();
        }
        self.controls.selected_text_with(|part| self.field_part(part))
    }

    /// ⌘A: every shape and edge of the page.
    fn select_all(&mut self) -> bool {
        let Some(d) = self.drawing.as_ref().map(|(d, _)| Arc::clone(d)) else { return false };
        self.selection = d
            .boxes
            .iter()
            .map(|(id, _)| id.clone())
            .chain(d.ways.iter().map(|(id, _)| id.clone()))
            .collect();
        true
    }
}

impl ui_components::Zoomable for DiagramView {
    fn zoom(&mut self, factor: f32, at: Point) -> bool {
        self.diagram.is_some() && self.camera.zoom_at((factor, at), (self.sheet(), self.scale))
    }

    fn zoom_level(&self) -> Option<f32> {
        self.diagram.as_ref().map(|_| self.camera.zoom)
    }

    fn reset_zoom(&mut self) -> bool {
        let center = self.sheet().center();
        self.diagram.is_some()
            && self.camera.zoom_at((1.0 / self.camera.zoom, center), (self.sheet(), self.scale))
    }
}

impl ui_components::Upkeep for DiagramView {
    /// Reading the file, or making the tiles in view.
    fn working(&self) -> bool {
        self.file.model().loading || !self.whole
    }

    /// The model (weighed once per version) and the tiles: in memory until they're on the
    /// GPU, then there.
    fn memory(&self) -> ViewMemory {
        let (ram, gpu) = self.tiles.memory();
        let thumbs = self.palette.thumbs.bytes();
        let model = self.diagram.as_ref().map_or(0, |d| match self.weighed.get() {
            Some((version, bytes)) if version == d.version => bytes,
            _ => {
                let bytes = d.doc.pages.iter().map(diagram_model::Page::weight).sum();
                self.weighed.set(Some((d.version, bytes)));
                bytes
            }
        });
        ViewMemory { ram: ram + model, gpu: gpu + thumbs }
    }

    /// Every cache let go (made again as it's drawn): the tiles (their textures), the
    /// drawing, the texts laid out, the palette's thumbnails.
    fn purge(&mut self) {
        self.tiles.clear();
        self.drawing = None;
        self.laid = ((0, 0), Vec::new());
        self.palette.thumbs.clear();
    }
}

impl ui_components::FileView for DiagramView {
    fn is_dirty(&self) -> bool {
        self.diagram.as_ref().is_some_and(Diagram::is_dirty)
    }

    /// Written over the file (through a temporary file renamed over it); what was written is
    /// what the file holds now (its report from the disk changes nothing).
    fn moved(&mut self, path: &std::path::Path) {
        path.clone_into(&mut self.path);
    }

    fn save(&mut self) -> std::io::Result<()> {
        // A text being typed in place is part of what's saved.
        if self.editing.is_some() {
            self.end_text();
        }
        let Some(d) = self.diagram.as_mut().filter(|d| d.is_dirty()) else { return Ok(()) };
        let text = d.doc.write();
        self.file.model().store().write(&self.path, text.as_bytes())?;
        d.mark_saved();
        // A read in flight read the file before this save: let go.
        self.file.send(FileMessage::Saved);
        self.file.drain();
        self.text = Some(fingerprint(&text));
        Ok(())
    }

    fn file_changed(&mut self) {
        self.start_reading();
    }
}
