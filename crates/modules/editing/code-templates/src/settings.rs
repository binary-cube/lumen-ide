//! The code templates' settings (`[code_templates]`): whether Tab puts them (`on_tab`),
//! whether they're offered in the completion list (`in_completion`) and whether the
//! languages' built-in ones are used besides the user's (`built_in`). Declared here, handed
//! to the module's state by [`apply`] at startup and after every change, shown in the
//! "Code templates" block of Settings → Editor ([`TemplateSettings`]), with a button opening
//! the templates' window.

use std::sync::Arc;

use i18n::t;
use settings_model::{Setting, SettingsService};
use workbench_model::{
    SettingsBlock, SettingsContribution, SettingsPage, SettingsRow, SettingsScope,
};

use crate::state::State;

/// `[code_templates] on_tab`: an abbreviation and Tab put its template.
pub const ON_TAB: Setting<bool> = Setting::new("code_templates", "on_tab", || true);

/// `[code_templates] in_completion`: the templates are offered in the completion list.
pub const IN_COMPLETION: Setting<bool> = Setting::new("code_templates", "in_completion", || true);

/// `[code_templates] built_in`: the languages' own templates are used besides the user's.
pub const BUILT_IN: Setting<bool> = Setting::new("code_templates", "built_in", || true);

/// The block's button opening the templates' window.
const OPEN: &str = "open";

/// What the settings switch on, as the module's state follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switches {
    pub on_tab: bool,
    pub in_completion: bool,
    pub built_in: bool,
}

impl Default for Switches {
    fn default() -> Self {
        Self { on_tab: true, in_completion: true, built_in: true }
    }
}

/// The settings' values handed to `state`.
pub fn apply(settings: &SettingsService, state: &State) {
    state.switch(Switches {
        on_tab: settings.get(&ON_TAB),
        in_completion: settings.get(&IN_COMPLETION),
        built_in: settings.get(&BUILT_IN),
    });
}

/// `value` saved (said in the log when it can't be).
fn save(settings: &SettingsService, setting: &Setting<bool>, value: bool) {
    if settings.get(setting) == value && settings.is_set(setting) {
        return;
    }
    if let Err(e) = settings.set(setting, value) {
        tracing::warn!(error = %e, "can't save a code templates' setting");
    }
}

/// The "Code templates" block of the settings window.
#[derive(Debug)]
pub struct TemplateSettings(pub Arc<State>);

impl SettingsContribution for TemplateSettings {
    fn id(&self) -> &'static str {
        "code_templates"
    }

    fn page(&self) -> &'static str {
        SettingsPage::EDITOR.id
    }

    fn order(&self) -> u16 {
        60
    }

    fn apply(&self, settings: &SettingsService) {
        apply(settings, &self.0);
    }

    fn block(&self, scope: SettingsScope<'_>) -> SettingsBlock {
        let s = scope.settings;
        let toggle = |(key, setting): (&'static str, &Setting<bool>),
                      (label, detail): (&str, &str)| {
            SettingsRow::Toggle {
                key,
                label: t(label),
                detail: t(detail),
                on: s.get(setting),
                default: Some(setting.default_value()),
            }
        };
        SettingsBlock {
            title: t("code_templates.settings_title"),
            detail: t("code_templates.settings_detail"),
            rows: vec![
                toggle(
                    ("on_tab", &ON_TAB),
                    ("code_templates.on_tab", "code_templates.on_tab_detail"),
                ),
                toggle(
                    ("in_completion", &IN_COMPLETION),
                    ("code_templates.in_completion", "code_templates.in_completion_detail"),
                ),
                toggle(
                    ("built_in", &BUILT_IN),
                    ("code_templates.built_in", "code_templates.built_in_detail"),
                ),
                SettingsRow::Actions {
                    text: t("code_templates.settings_open_detail"),
                    buttons: vec![(OPEN, t("code_templates.settings_open"))],
                },
            ],
        }
    }

    fn choose(&self, scope: SettingsScope<'_>, key: &'static str, value: i64) {
        let setting = match key {
            "on_tab" => &ON_TAB,
            "in_completion" => &IN_COMPLETION,
            "built_in" => &BUILT_IN,
            _ => return,
        };
        save(scope.settings, setting, value != 0);
        apply(scope.settings, &self.0);
    }

    fn command(&self, action: &'static str) -> Option<command_model::CommandId> {
        (action == OPEN).then_some(crate::MANAGE)
    }

    /// The templates' window opens as a tab, behind the settings.
    fn command_leaves(&self, action: &'static str) -> bool {
        action == OPEN
    }
}

#[cfg(test)]
#[path = "../tests/unit/settings.rs"]
mod tests;
