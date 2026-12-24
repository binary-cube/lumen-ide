//! A preview asked for by a module (`WorkbenchHost::show_preview`): a provider offered only on
//! request (a page rendered) is asked for the active file, its view made and set beside the
//! text, Split, as a preview opened with its file is. The app knows nothing of what it shows.

use super::*;

impl Workbench {
    /// The active file shown by the provider `id`'s preview, beside its text (see the module's
    /// doc); one already there switched to Split. `false`: none was shown.
    pub(super) fn show_preview(&mut self, id: &str) -> bool {
        let Some(tab) = self.tabs.get_mut(self.active) else { return false };
        if let Some(v) = tab.viewer.as_mut().filter(|v| v.provider == id) {
            v.mode = ViewMode::Split;
            tab.sync_bounds(self.editor_frame.area, self.scale);
            return true;
        }
        let Some(path) = tab.doc.path().map(Path::to_path_buf) else { return false };
        let provider = self.support.viewers.iter().find(|p| p.id() == id).map(Arc::clone);
        let Some(provider) = provider else { return false };
        if provider.kind(&path) != Some(ui_workbench::ViewerKind::Preview) {
            return false;
        }
        let mut viewer = match provider.open(&path) {
            Ok(viewer) => viewer,
            Err(e) => {
                tracing::warn!(viewer = provider.id(), error = %e, "the preview didn't open");
                return false;
            }
        };
        self.give_sizes(viewer.as_mut());
        viewer.set_data(&self.restored());
        let mut v = TabViewer::new(
            viewer,
            (provider.id(), ui_workbench::ViewerKind::Preview),
            ViewMode::Split,
        );
        v.split = self.new_preview_split(provider.id());
        let Some(tab) = self.tabs.get_mut(self.active) else { return false };
        tab.viewer = Some(v);
        tab.sync_bounds(self.editor_frame.area, self.scale);
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/workbench/previews.rs"]
mod tests;
