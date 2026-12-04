//! A folder's size measured, the change made of the dialog, OK applying it (recursively when
//! asked): each a message to the model, which runs them; the checksums computed.

use super::*;

impl PropertiesView {
    /// The chosen folders, measured together in the background.
    pub(crate) fn measure(&mut self) {
        self.tell(PropertiesMessage::Measure);
    }

    /// What OK applies (`None`: nothing changed, or the octal typed isn't a mode).
    pub(crate) fn change(&self) -> Option<remote::properties::PropertiesChange> {
        if self.octal_invalid() {
            return None;
        }
        self.model().change()
    }

    pub(super) fn has_folders(&self) -> bool {
        self.model().has_folders()
    }

    /// OK: applied at once, or (recursively) what's in the folders counted and asked first.
    pub(crate) fn ok(&mut self) {
        if self.octal_invalid() {
            return;
        }
        self.tell(PropertiesMessage::Ok);
    }

    /// A footer's button: OK (Apply once asked), Back, Stop, Cancel / Close.
    pub(super) fn footer(&mut self, hit: Hit) {
        match hit {
            Hit::Ok => self.ok(),
            Hit::Back => self.tell(PropertiesMessage::Back),
            Hit::Stop => self.tell(PropertiesMessage::Stop),
            Hit::Close => self.action = Some(ViewerAction::Close),
            _ => {}
        }
    }

    /// The measure stopped (by its button).
    pub(super) fn stop_measure(&mut self) {
        self.tell(PropertiesMessage::StopMeasure);
    }

    /// Each chosen file's digest computed (in the background).
    pub(crate) fn calculate(&mut self) {
        let Some(project) = self.data.as_ref().map(|d| d.project) else { return };
        let Some(state) = crate::session::session(project) else { return };
        self.sums.start(Arc::clone(&state.connector), state.saved.local.clone(), state.wake());
    }
}
