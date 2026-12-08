//! Where the chosen template applies: anywhere, or one of the places its languages name (a
//! class's body, a rule's declarations), as the languages contributed them. A dropdown: its
//! field in the form, the shared list under it.

use ui_components::picker::{PickerEvent, PickerItem};

use super::*;

impl ManagerView {
    /// Where `data` may apply, in the list's order: anywhere, then its languages' places
    /// (each once); the one it names kept even if no language names it (its languages
    /// changed, a file written by hand). Each with its name.
    pub(super) fn place_choices(&self, data: &TemplateData) -> Vec<(Option<String>, String)> {
        let mut choices = vec![(None, i18n::t("code_templates.anywhere"))];
        let languages = self.state.languages();
        let named =
            data.languages.iter().filter_map(|l| languages.iter().find(|t| t.language == l));
        for context in named.flat_map(|l| l.contexts) {
            if !choices.iter().any(|(id, _)| id.as_deref() == Some(context.id)) {
                choices.push((Some(context.id.to_owned()), i18n::t(context.name)));
            }
        }
        if let Some(own) = &data.context
            && !choices.iter().any(|(id, _)| id.as_ref() == Some(own))
        {
            choices.push((Some(own.clone()), own.clone()));
        }
        choices
    }

    /// The places' list opened under its field, the one in force chosen.
    pub(super) fn open_places(&mut self) {
        let Some(draft) = self.draft() else { return };
        let choices = self.place_choices(&draft.data);
        let chosen = choices.iter().position(|(id, _)| *id == draft.data.context);
        let items = choices
            .iter()
            .map(|(_, name)| PickerItem { label: name.clone(), ..PickerItem::default() })
            .collect();
        self.places_listed = choices.into_iter().map(|(id, _)| id).collect();
        self.places.open(items, chosen);
        self.with_controls(|c, parts| c.focus(parts, Some(PLACES)));
    }

    /// A place chosen in the list: the draft applies there.
    pub(super) fn placed(&mut self) {
        let Some(PickerEvent::Chosen(at)) = self.places.take_event() else { return };
        let Some(context) = self.places_listed.get(at).cloned() else { return };
        self.applies(context);
    }

    /// Where it applies changed.
    pub(super) fn applies(&mut self, context: Option<String>) {
        let Some(draft) = self.draft() else { return };
        if draft.data.context == context || !draft.editable() {
            return;
        }
        let data = TemplateData { context, ..draft.data.clone() };
        self.store.send(ManagerMessage::Edit(data));
        self.store.drain();
    }
}
