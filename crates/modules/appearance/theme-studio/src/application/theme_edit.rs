//! The theme being edited as a model (the component rule): the themes it can start from
//! (read once: the gallery's thumbnails, its dark / light filter), the one it started from
//! and that theme as read (what "↺" and the changes compare with), the draft, where it's
//! saved (the project or everywhere), and whether its decorations were handed over to be
//! drawn with every theme.
//!
//! Nothing here is read or written elsewhere: a change is a rule applied to the draft
//! (the view's rows know how a row changes the theme), with the starting theme beside it.

use reactive::{Model, Tracked, Write};
use theming::studio::{StudioInput, ThemeDraft};

/// A change to the draft: the draft, the starting theme beside it.
pub type Edit = Box<dyn FnOnce(&mut ThemeDraft, &ThemeDraft) + Send>;

/// The model's state.
#[derive(Debug, Default)]
pub struct ThemeEdit {
    /// What the studio was opened with (`None`: not yet).
    pub input: Tracked<Option<StudioInput>>,
    /// Every theme's colors, read once.
    pub thumbs: Tracked<Vec<Option<ThemeDraft>>>,
    /// The theme it started from (its place in the input's themes), and that theme as read.
    pub base: Tracked<usize>,
    pub base_draft: Tracked<Option<ThemeDraft>>,
    /// The theme as edited.
    pub draft: Tracked<Option<ThemeDraft>>,
    /// Saved for every project (else only for the current one).
    pub global: Tracked<bool>,
    /// The draft's decorations were handed over to be drawn with every theme.
    pub decorations_given: Tracked<bool>,
}

/// What changes it.
pub enum EditMessage {
    /// Opened with these themes (once: opened again, it keeps the draft).
    Open(StudioInput),
    /// Started from theme `i` (the draft is that theme again).
    Base(usize),
    /// The draft changed by a rule.
    Edit(Edit),
    /// Every change undone: the draft as the starting theme has it.
    Discard,
    Global(bool),
    /// The decorations handed over to be drawn with every theme.
    DecorationsGiven,
}

impl ThemeEdit {
    /// The source of the theme it started from (what the draft is composed over).
    pub fn template(&self) -> Option<&str> {
        let theme = self.input.get().as_ref()?.themes.get(*self.base.get())?;
        Some(theme.source.as_str())
    }
}

impl Model for ThemeEdit {
    type Message = EditMessage;
    const NAME: &'static str = "theme-edit";

    fn apply(&mut self, message: EditMessage, write: &mut Write) {
        match message {
            EditMessage::Open(input) => {
                if self.input.get().is_some() {
                    return;
                }
                self.thumbs.set(write, input.themes.iter().map(|th| th.draft()).collect());
                self.input.set(write, Some(input));
            }
            EditMessage::Base(i) => {
                let read = self.input.get().as_ref().and_then(|input| input.themes.get(i)?.draft());
                self.base.set(write, i);
                self.base_draft.set(write, read.clone());
                self.draft.set(write, read);
                self.decorations_given.set_if_changed(write, false);
            }
            EditMessage::Edit(edit) => {
                let Some(base) = self.base_draft.get() else { return };
                self.draft.update(write, |draft| {
                    if let Some(draft) = draft {
                        edit(draft, base);
                    }
                });
            }
            EditMessage::Discard => {
                let base = self.base_draft.get().clone();
                self.draft.set(write, base);
            }
            EditMessage::Global(global) => self.global.set_if_changed(write, global),
            EditMessage::DecorationsGiven => self.decorations_given.set(write, true),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/theme_edit.rs"]
mod tests;
