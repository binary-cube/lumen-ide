//! The buttons modules put in the editor's top-right corner for the files they know (`FileCornerContribution`: a page's
//! Preview), in the shared corner bar (`ui_workbench::corner_bar`, the preview's switch's
//! too), drawn when the tab shows its text without a view of its own; a click runs the
//! module's command. The app knows none of them.

use super::*;

/// A button drawn in a file's corner: where, whose, and the row it stands for (one of a list
/// shown as buttons: a browser).
#[derive(Debug, Clone)]
pub(super) struct FileCornerHit {
    pub rect: Rect,
    pub corner: workbench_model::FileCornerContribution,
    pub row: Option<workbench_model::ListedRow>,
}

impl Workbench {
    /// The active tab's file's corner buttons (the modules', one per contribution or one per
    /// row of a list shown as buttons), not placed yet.
    pub(super) fn file_corner_hits(&self) -> Vec<FileCornerHit> {
        let Some(tab) = self.tabs.get(self.active) else { return Vec::new() };
        let Some(path) = tab.doc.path().map(Path::to_path_buf) else { return Vec::new() };
        let Some(extension) = path.extension().and_then(|e| e.to_str()).map(str::to_owned) else {
            return Vec::new();
        };
        let target = workbench_model::Target::new(path, false);
        let context =
            workbench_model::ActionContext::new(workbench_model::MenuPlace::Tab, vec![target]);
        let mut hits = Vec::new();
        for corner in self.support.file_corners.iter().filter(|c| c.shows_on(&extension)) {
            match &corner.rows {
                Some(list) => hits.extend(list.rows(self, &context).into_iter().map(|row| {
                    FileCornerHit { rect: Rect::default(), corner: corner.clone(), row: Some(row) }
                })),
                None => {
                    hits.push(FileCornerHit {
                        rect: Rect::default(),
                        corner: corner.clone(),
                        row: None,
                    });
                }
            }
        }
        hits
    }

    /// The buttons `hits` stand for in a corner bar.
    pub(super) fn corner_buttons(
        hits: &[FileCornerHit],
    ) -> Vec<ui_workbench::corner_bar::CornerButton> {
        hits.iter()
            .map(|h| ui_workbench::corner_bar::CornerButton {
                icon: h.row.as_ref().and_then(|r| r.icon).unwrap_or(h.corner.icon),
                ..Default::default()
            })
            .collect()
    }

    /// The active tab's corner buttons, drawn over its text when it has no view of its own
    /// showing (a preview's are drawn in its bar, after its own).
    pub(super) fn paint_file_corner(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        // A view of its own has its own corner; the find bar stands where the bar would.
        let mut hits = if tab.viewer.is_none() && !tab.find_open {
            self.file_corner_hits()
        } else {
            Vec::new()
        };
        if !hits.is_empty() {
            let buttons = Self::corner_buttons(&hits);
            let painter = ui_workbench::Painter {
                text,
                scene,
                palette: &self.palette,
                icons: &self.look.icons,
            };
            let rects = ui_workbench::corner_bar::paint(
                (self.corner_area(), self.scale),
                &buttons,
                painter,
            );
            for (hit, rect) in hits.iter_mut().zip(rects) {
                hit.rect = rect;
            }
        }
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.viewer.is_none()
        {
            tab.corner = hits;
        }
    }

    /// The corner button at `p` on the active tab, if any.
    pub(super) fn corner_at(&self, p: Point) -> Option<FileCornerHit> {
        let tab = self.tabs.get(self.active)?;
        tab.corner.iter().find(|h| h.rect.contains(p)).cloned()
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

impl Workbench {
    /// Where the active tab's corner buttons float: its area under a module's bar (never
    /// over the bar's own buttons).
    pub(super) fn corner_area(&self) -> Rect {
        let area = self.editor_frame.area;
        let Some(bar) = self.tabs.get(self.active).and_then(|t| t.toolbar.as_ref()) else {
            return area;
        };
        let top = bar.bounds.max_y().clamp(area.min_y(), area.max_y());
        Rect::new((area.min_x(), top), (area.size.width, area.max_y() - top))
    }
}
