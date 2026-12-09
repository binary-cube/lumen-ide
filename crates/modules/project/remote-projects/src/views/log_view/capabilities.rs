//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Upkeep for TransferLog {}

impl ui_components::InTab for TransferLog {
    /// A fixed tab of the Remote window (as Git's Log and Changes): never closed.
    fn closable(&self) -> bool {
        false
    }
}

impl TransferLog {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.project
            .and_then(crate::session::session)
            .is_some_and(|s| s.busy.load(std::sync::atomic::Ordering::Relaxed) > 0)
    }
}
