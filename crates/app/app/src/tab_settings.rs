//! Settings → Editor → Provisional tabs (plan 117): whether a file browsed opens in its
//! group's provisional tab (declared in `settings.rs`, read where a file is asked to open).

use i18n::t;
use workbench_model::{
    SettingsBlock, SettingsContribution, SettingsPage, SettingsRow, SettingsScope,
};

use crate::settings::PROVISIONAL_TABS;

/// "Provisional tabs".
#[derive(Debug)]
pub struct ProvisionalTabsSettings;

impl SettingsContribution for ProvisionalTabsSettings {
    fn id(&self) -> &'static str {
        "provisional_tabs"
    }

    fn page(&self) -> &'static str {
        SettingsPage::EDITOR.id
    }

    fn page_info(&self) -> Option<SettingsPage> {
        Some(SettingsPage::EDITOR)
    }

    fn order(&self) -> u16 {
        30
    }

    fn block(&self, scope: SettingsScope<'_>) -> SettingsBlock {
        SettingsBlock {
            title: t("settings.provisional_tabs"),
            detail: t("settings.provisional_tabs_detail"),
            rows: vec![
                SettingsRow::Toggle {
                    key: "provisional_tabs",
                    detail: t("settings.provisional_tabs_toggle_detail"),
                    default: Some(PROVISIONAL_TABS.default_value()),
                    label: t("settings.provisional_tabs_toggle"),
                    on: scope.settings.get(&PROVISIONAL_TABS),
                },
                SettingsRow::Notes(vec![
                    t("settings.provisional_tabs_note_1"),
                    t("settings.provisional_tabs_note_2"),
                ]),
            ],
        }
    }

    fn choose(&self, scope: SettingsScope<'_>, key: &'static str, value: i64) {
        if key == "provisional_tabs"
            && let Err(e) = scope.settings.set(&PROVISIONAL_TABS, value != 0)
        {
            tracing::warn!(error = %e, "can't save the provisional tabs option");
        }
    }
}
