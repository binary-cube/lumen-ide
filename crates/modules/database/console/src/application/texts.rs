//! The consoles' texts a jump looks through, as a model (the component rule): each console's
//! text (`None`: not read yet; an open tab's given as it is, unsaved changes included). Those
//! not known are read from their files in the background, once, on the project's console
//! pool; they come one by one through its inbox, so what's found is worked out again as they
//! do.

use std::path::PathBuf;

use reactive::{Effects, Inbox, Model, Tracked, Write};

/// The files to read (each console's place among the texts), and where each one goes.
type Asked = (Vec<(usize, PathBuf)>, Inbox<TextsMessage>);

/// The model's state.
#[derive(Debug)]
pub struct ConsoleTexts {
    /// How the consoles' files are read (the domain's port).
    files: std::sync::Arc<dyn database_console_domain::ConsoleFiles>,
    pub texts: Tracked<Vec<Option<String>>>,
    asked: Option<Asked>,
    pub reading: bool,
}

/// What changes it.
#[derive(Debug)]
pub enum TextsMessage {
    /// The texts known when it opens (an open tab's, or none).
    Open(Vec<Option<String>>),
    /// The files of those not known read (once), each one told through `inbox`.
    Read(Vec<(usize, PathBuf)>, Inbox<TextsMessage>),
    Text(usize, String),
    Done,
}

impl Default for ConsoleTexts {
    fn default() -> Self {
        Self::new(std::sync::Arc::new(database_console_domain::Unwired))
    }
}

impl ConsoleTexts {
    /// A model reading the consoles' files through `files`.
    pub fn new(files: std::sync::Arc<dyn database_console_domain::ConsoleFiles>) -> Self {
        Self { files, texts: Tracked::default(), asked: None, reading: false }
    }

    /// Every console's text is known.
    pub fn all_read(&self) -> bool {
        self.texts.get().iter().all(Option::is_some)
    }

    /// How many are known.
    pub fn known(&self) -> usize {
        self.texts.get().iter().filter(|t| t.is_some()).count()
    }
}

impl Model for ConsoleTexts {
    type Message = TextsMessage;
    const NAME: &'static str = "console-texts";

    fn apply(&mut self, message: TextsMessage, write: &mut Write) {
        match message {
            TextsMessage::Open(texts) => self.texts.set(write, texts),
            TextsMessage::Read(files, inbox) => {
                if self.reading || self.all_read() {
                    return;
                }
                self.reading = true;
                self.asked = Some((files, inbox));
                self.texts.update(write, |_| ());
            }
            TextsMessage::Text(i, text) => self.texts.update(write, |texts| {
                if let Some(slot) = texts.get_mut(i) {
                    *slot = Some(text);
                }
            }),
            TextsMessage::Done => self.reading = false,
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, TextsMessage>) {
        let Some((files, inbox)) = self.asked.take() else { return };
        let reader = std::sync::Arc::clone(&self.files);
        let job = move || {
            for (i, file) in files {
                inbox.send(TextsMessage::Text(i, reader.head(&file)));
            }
            TextsMessage::Done
        };
        run.start_or(kernel::work::Work::on("db-console"), ("read", 1), (job, TextsMessage::Done));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/texts.rs"]
mod tests;
