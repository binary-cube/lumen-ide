//! The chosen template's languages: chosen in a list of those the loaded languages tell of
//! (each module offering its own), several at once; none: every language. A dropdown: its
//! field in the form, the shared list under it, staying open while they're ticked.

use ui_components::picker::{ItemRows, PickerEvent, PickerItem};

use super::*;

impl ManagerView {
    /// The languages `data` may name, in the list's order: those the loaded languages tell
    /// of, by name, but those living inside another's files (PHP's code in a Blade file, a
    /// Markdown text's inline parts: they share their parent's file, its templates theirs),
    /// then those it names that no module tells of (a file written by hand) kept.
    pub(super) fn language_choices(&self, data: &TemplateData) -> Vec<String> {
        let told = self.state.languages();
        let inside = |l: &TemplateLanguage| {
            told.iter().any(|p| l.parents.contains(&p.language) && p.sample == l.sample)
        };
        let mut choices: Vec<String> =
            told.iter().filter(|l| !inside(l)).map(|l| l.language.to_owned()).collect();
        choices.sort();
        choices.dedup();
        for own in &data.languages {
            if !choices.iter().any(|c| c.eq_ignore_ascii_case(own)) {
                choices.push(own.clone());
            }
        }
        choices
    }

    /// The languages' list opened under its field, those named ticked.
    pub(super) fn open_languages(&mut self) {
        let Some(draft) = self.draft() else { return };
        let choices = self.language_choices(&draft.data);
        let named = |l: &String| draft.data.languages.iter().any(|n| n.eq_ignore_ascii_case(l));
        let ticked = (0..choices.len()).filter(|&i| named(&choices[i]));
        let ticked = ticked.collect();
        let items =
            choices.iter().map(|l| PickerItem { label: l.clone(), ..PickerItem::default() });
        self.languages.open_many(items.collect(), ticked, Box::new(ItemRows::default()));
        self.languages_listed = choices;
        self.with_controls(|c, parts| c.focus(parts, Some(LANGUAGES)));
    }

    /// A language ticked or not in the list: named by the draft or no more (the first one
    /// named stays its first: its body's colors, its preview).
    pub(super) fn languages_toggled(&mut self) {
        let Some(PickerEvent::Toggled(at)) = self.languages.take_event() else { return };
        let Some(language) = self.languages_listed.get(at).cloned() else { return };
        self.toggle_language(language);
    }

    /// `language` named by the draft, or no more.
    pub(super) fn toggle_language(&mut self, language: String) {
        let Some(draft) = self.draft() else { return };
        if !draft.editable() {
            return;
        }
        let mut data = draft.data.clone();
        match data.languages.iter().position(|l| l.eq_ignore_ascii_case(&language)) {
            Some(i) => {
                data.languages.remove(i);
            }
            None => data.languages.push(language),
        }
        self.body.set_code(Some(data.languages.first().map_or("", String::as_str)));
        self.store.send(ManagerMessage::Edit(data));
        self.store.drain();
    }
}
