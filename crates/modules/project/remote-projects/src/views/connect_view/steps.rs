//! Moving through the wizard: the steps' buttons (next, back, test, sign in, save), each a
//! message to its model with what the fields hold.

use super::*;

impl ConnectView {
    /// Enter: the step's main action (editing, on the form and the options: Save).
    pub(super) fn next(&mut self) {
        match self.step() {
            Step::Connection | Step::Contents if self.editing() => self.save(),
            Step::Connection => self.browse(),
            // The typed path: gone there.
            Step::Folder if !self.on_list => {
                let dir = self.value(Field::Path);
                let dir = if dir.starts_with('/') { dir } else { join(self.current(), &dir) };
                self.go(dir);
            }
            Step::Folder => self.choose(),
            Step::Contents => self.connect(),
        }
    }

    /// Step 1 → 2: connects (a session kept for browsing) and lands where the user does
    /// (editing: in the saved folder).
    pub(super) fn browse(&mut self) {
        let form = self.form();
        self.tell(WizardMessage::SignIn { form, test: false });
    }

    /// Editing: signs in with what's typed, and says how it went (it stays on the step).
    pub(super) fn test(&mut self) {
        let form = self.form();
        self.tell(WizardMessage::SignIn { form, test: true });
    }

    /// Editing: keeps the connection as typed (its secret with it, a new one replacing the
    /// kept), in the background; then the project reconnects with it if it's open.
    pub(super) fn save(&mut self) {
        let form = self.form();
        self.tell(WizardMessage::Save(form));
    }

    pub(super) fn back(&mut self) {
        self.tell(WizardMessage::Back);
    }

    /// Step 2: goes into `dir` (absolute).
    pub(super) fn go(&mut self, dir: String) {
        self.tell(WizardMessage::Go(dir));
    }

    /// Step 2 → 3: the folder chosen; its tree listed.
    pub(super) fn choose(&mut self) {
        self.tell(WizardMessage::Choose);
    }

    /// Downloads everything (but the exclusions) in parallel, saves the connection.
    pub(super) fn connect(&mut self) {
        let form = self.form();
        self.tell(WizardMessage::Connect(form));
    }

    pub(super) fn toggle(&mut self, i: usize) {
        self.tell(WizardMessage::Toggle(i));
    }

    pub(super) fn expand(&mut self, i: usize) {
        self.tell(WizardMessage::Expand(i));
    }
}
