//! The buttons modules put in the editor's top-right corner for the files they know (`FileCornerContribution`: a page's
//! Preview), in the shared corner bar (`ui_workbench::corner_bar`, the preview's switch's
//! too), drawn when the tab shows its text without a view of its own; a click runs the
//! module's command. The app knows none of them.

use super::*;

impl Workbench {
    /// The active tab's corner buttons (the modules' for its file), drawn over its text when
    /// it has no view of its own showing.
    pub(super) fn paint_file_corner(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        let support = Arc::clone(&self.support);
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        tab.corner.clear();
        // A view of its own has its own corner; the find bar stands where the bar would.
        if tab.viewer.is_some() || tab.find_open {
            return;
        }
        let extension = tab.doc.path().and_then(|p| p.extension()).and_then(|e| e.to_str());
        let Some(extension) = extension else { return };
        let shown: Vec<workbench_model::FileCornerContribution> =
            support.file_corners.iter().filter(|c| c.shows_on(extension)).cloned().collect();
        if shown.is_empty() {
            return;
        }
        let buttons: Vec<ui_workbench::corner_bar::CornerButton> = shown
            .iter()
            .map(|c| ui_workbench::corner_bar::CornerButton { icon: c.icon, ..Default::default() })
            .collect();
        let painter =
            ui_workbench::Painter { text, scene, palette: &self.palette, icons: &self.icons };
        let rects =
            ui_workbench::corner_bar::paint((self.editor_area, self.scale), &buttons, painter);
        tab.corner = rects.into_iter().zip(shown).collect();
    }

    /// The corner button at `p` on the active tab, if any.
    pub(super) fn corner_at(&self, p: Point) -> Option<workbench_model::FileCornerContribution> {
        let tab = self.tabs.get(self.active)?;
        tab.corner.iter().find(|(r, _)| r.contains(p)).map(|(_, c)| c.clone())
    }

    /// The menu of the active tab's corner button `corner` (after its command ran), opened
    /// under `under`: its rows for the active file.
    pub(super) fn open_corner_menu(
        &mut self,
        corner: &workbench_model::FileCornerContribution,
        under: Rect,
    ) {
        let Some(list) = corner.menu.clone() else { return };
        let path = self.tabs.get(self.active).and_then(|t| t.doc.path().map(Path::to_path_buf));
        let targets = path.map(|p| workbench_model::Target::new(p, false)).into_iter().collect();
        let context = workbench_model::ActionContext::new(workbench_model::MenuPlace::Tab, targets);
        let entries: Vec<ui_workbench::MenuEntry> = list
            .rows(self, &context)
            .into_iter()
            .map(|row| ui_workbench::MenuEntry::Item {
                id: corner.row_id(&row.argument),
                label: row.label,
                shortcut: None,
                icon: row.icon,
                on: None,
                look: Default::default(),
            })
            .collect();
        if !entries.is_empty() {
            let at = super::viewers::menu_under(under, self.scale);
            self.open_context_menu(entries, at);
        }
    }

    /// A row of a corner button's menu was clicked (`id`): what its list runs. `None`: not
    /// such a row.
    pub(super) fn run_corner_row(&mut self, id: &str) -> Option<bool> {
        let support = Arc::clone(&self.support);
        let (corner, argument) =
            support.file_corners.iter().find_map(|c| Some((c, c.argument(id)?)))?;
        let list = corner.menu.as_ref()?;
        Some(list.run(self, argument))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/workbench/corner.rs"]
mod tests;
