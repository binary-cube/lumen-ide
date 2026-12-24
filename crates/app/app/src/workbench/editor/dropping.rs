//! A side panel's row dragged out over the active tab's text, whose bar takes files (a note's
//! attachment on a note's page): while it moves, where it would go is worked out (the byte
//! under the mouse, its caret) and shown — a caret in the accent there, the row's name by the
//! mouse —; let go there, the files go to the bar and the panel gives its drag up.

use super::super::*;

/// Where a panel's dragged files would go in the text: the byte, its caret, the name shown.
#[derive(Debug, Clone)]
pub(in crate::workbench) struct SideDrop {
    pub at: Point,
    pub offset: usize,
    pub caret: Rect,
    pub name: String,
}

impl Workbench {
    /// A side panel's drag at `p`: where its files would go in the text, when they would.
    /// `true`: what's shown changed.
    pub(in crate::workbench) fn follow_side_drag(
        &mut self,
        text: &mut TextSystem,
        p: Point,
    ) -> bool {
        let was = self.side.drop.is_some();
        self.side.drop = self.side_drop_at(text, p);
        was || self.side.drop.is_some()
    }

    fn side_drop_at(&mut self, text: &mut TextSystem, p: Point) -> Option<SideDrop> {
        let side = self.tools.sides.iter().find(|s| s.dragging)?;
        if side.bounds.contains(p) || self.active_overlay().is_some() {
            return None;
        }
        let tab = self.tabs.get(self.active)?;
        if !tab.editor_visible() || !tab.view.bounds().contains(p) {
            return None;
        }
        let files = side.panel.dragged_files();
        let first = files.first()?;
        if !tab.toolbar.as_ref().is_some_and(|t| t.bar.accepts_files(&files)) {
            return None;
        }
        let name = first.file_name()?.to_string_lossy().into_owned();
        // Several files: the first's name and how many more.
        let name = match files.len() {
            1 => name,
            n => format!("{name} +{}", n - 1),
        };
        let palette = self.palette.clone();
        let tab = self.tabs.get_mut(self.active)?;
        let offset = tab.view.offset_at(p, (&tab.doc, &tab.folds), (text, &palette));
        let caret = tab.view.offset_rect(offset, (&tab.doc, &tab.folds), (text, &palette));
        Some(SideDrop { at: p, offset, caret, name })
    }

    /// The text scrolled under a panel's drag: where it would go worked out again.
    pub fn refresh_side_drop(&mut self, text: &mut TextSystem) {
        if let Some(at) = self.side.drop.as_ref().map(|d| d.at) {
            self.side.drop = self.side_drop_at(text, at);
        }
    }

    /// The release of a side panel's drag where its files would go in the text: handed to
    /// the tab's bar, the panel's drag given up. `false`: not there (the release is the
    /// panel's as ever).
    pub(in crate::workbench) fn drop_files_on_text(&mut self, text: &mut TextSystem) -> bool {
        // Worked out again where the mouse is now: the text may have scrolled, or another
        // tab come forward, since it last moved.
        let Some(drop) = self.side.drop.take() else { return false };
        let Some(drop) = self.side_drop_at(text, drop.at) else { return false };
        let Some(side) = self.tools.sides.iter_mut().find(|s| s.dragging) else { return false };
        let files = side.panel.dragged_files();
        if files.is_empty() {
            return false;
        }
        side.panel.give_up_drag();
        side.dragging = false;
        let _ = side.panel.release();
        let action = self
            .tabs
            .get_mut(self.active)
            .and_then(|t| t.toolbar.as_mut())
            .and_then(|t| t.bar.drop_files((files, drop.offset)));
        if let Some(action) = action {
            match self.toolbar_action(text, action) {
                MouseResult::None | MouseResult::Redraw => {}
                result => self.actions.request = Some(result),
            }
        }
        self.move_focus(Focus::Editor);
        true
    }

    /// Where the dragged files would go: a caret in the accent at the byte, the row's name
    /// by the mouse; over everything.
    pub(in crate::workbench) fn paint_side_drop(&self, text: &mut TextSystem, scene: &mut Scene) {
        let Some(drop) = &self.side.drop else { return };
        // Only while a panel's drag goes on (one closed meanwhile shows nothing).
        if !self.tools.sides.iter().any(|s| s.dragging) {
            return;
        }
        let width = (CARET_WIDTH * self.scale).round().max(1.0);
        let caret = Rect::new(
            (drop.caret.min_x() - width / 2.0, drop.caret.min_y()),
            (width, drop.caret.size.height),
        );
        scene.push_layer(None).quad(Quad::filled(caret, self.palette.accent).rounded(width / 2.0));
        let icon = self.look.icons.id("file").map(|id| (id, self.palette.accent));
        self.paint_drag_pill((text, scene), (&drop.name, icon), drop.at);
    }
}

/// The drop's caret width (logical pixels): wider than the text's, to be seen.
const CARET_WIDTH: f32 = 2.0;
