//! Templates given and taken, as the manager's tab offers it: "Export…" on a template's row
//! or a folder's (every template under it), "Import…" beside "+" (into the global templates)
//! and on a place's folder (into it); the system's dialogs pick the file, the model does the
//! rest on its worker; a templates' file dropped on the tab is imported too. How it went
//! comes back as a notification.

use code_templates_domain::{EntryKey, Scope};
use ui_components::{AppRequest, FilesTaken, ViewMenuEntry, ViewerAction};
use workbench_model::Notification;

use super::{ManagerMessage, ManagerView, RowKey};
use crate::application::exchange::Exchange;

/// The menu's rows.
pub(super) const EXPORT: &str = "export";
pub(super) const IMPORT_HERE: &str = "import_here";
/// The commands the system's dialogs answer with.
const PICKED_SAVE: &str = "picked-save:";
const PICKED_FILE: &str = "picked-file:";
/// The name an export's file is offered with.
const EXPORT_NAME: &str = "templates.toml";

/// Templates given and taken, as the view follows them.
#[derive(Debug, Default)]
pub(super) struct Exchanging {
    /// The templates exported once their file is picked, and the place a picked file is
    /// imported into.
    exporting: Vec<EntryKey>,
    importing: Option<Scope>,
    /// The row its menu was opened on.
    menu_on: Option<RowKey>,
    /// The question's answers as drawn last, and where it's drawn (empty: not asked).
    pub(super) answers: Vec<kernel::Rect>,
    pub(super) area: kernel::Rect,
    /// How it went, for the app to show.
    told: Vec<Notification>,
}

impl ManagerView {
    /// The rows a right-click on `key` adds: "Export…" (a template, or those under a folder),
    /// "Import…" on a place's folder that can be changed.
    pub(super) fn exchange_menu(&mut self, key: &RowKey) -> Vec<ViewMenuEntry> {
        self.exchanging.menu_on = Some(key.clone());
        let mut entries = Vec::new();
        if !self.rows.templates_at(key).is_empty() {
            let export = ViewMenuEntry::item(EXPORT, i18n::t("code_templates.export"));
            entries.push(export.with_icon("upload"));
        }
        if matches!(key, RowKey::Place(Scope::Global | Scope::Project)) {
            let import = ViewMenuEntry::item(IMPORT_HERE, i18n::t("code_templates.import"));
            entries.push(import.with_icon("download"));
        }
        entries
    }

    /// "Import…" beside "+": into the global templates.
    pub(super) fn import_asked(&mut self) {
        self.pick_import(Scope::Global);
    }

    fn pick_import(&mut self, scope: Scope) {
        self.exchanging.importing = Some(scope);
        self.action = Some(ViewerAction::Request(AppRequest::PickFile(None)));
    }

    /// A command of giving or taking: `true` if it was one.
    pub(super) fn exchange_command(&mut self, id: &str) -> bool {
        if let Some(path) = id.strip_prefix(PICKED_SAVE) {
            let keys = std::mem::take(&mut self.exchanging.exporting);
            if !keys.is_empty() {
                self.store.send(ManagerMessage::Export(keys, path.into()));
                self.store.drain();
            }
            return true;
        }
        if let Some(path) = id.strip_prefix(PICKED_FILE) {
            self.import_from(path.into());
            return true;
        }
        let on = self.exchanging.menu_on.take();
        match (id, on) {
            (EXPORT, Some(key)) => {
                self.exchanging.exporting = self.rows.templates_at(&key);
                let name = EXPORT_NAME.to_owned();
                let ask = AppRequest::PickSavePath { start: None, name };
                self.action = Some(ViewerAction::Request(ask));
                true
            }
            (IMPORT_HERE, Some(RowKey::Place(scope))) => {
                self.pick_import(scope);
                true
            }
            _ => false,
        }
    }

    /// File `path` brought into the place asked (the global templates when none was: a file
    /// dropped on the tab).
    pub(super) fn import_from(&mut self, path: std::path::PathBuf) {
        let scope = self.exchanging.importing.take().unwrap_or(Scope::Global);
        self.store.send(ManagerMessage::Import(path, scope));
        self.store.drain();
    }

    /// How giving or taking went, told once as a notification; the keys go to the rows while
    /// a question is asked (the form under it isn't shown).
    pub(super) fn follow_exchange(&mut self) {
        let told = match self.store.model().exchange.get() {
            None => return,
            Some(Exchange::Asking { .. }) => {
                if matches!(self.controls.focused(), Some(f) if f != super::ROWS && f != super::SEARCH)
                {
                    self.keys_to_rows();
                }
                return;
            }
            Some(Exchange::Imported { added, left_out: 0 }) => {
                Notification::info(i18n::tr!("code_templates.imported", count = *added))
            }
            Some(Exchange::Imported { added, left_out }) => Notification::info(i18n::tr!(
                "code_templates.imported_some",
                count = *added,
                left = *left_out
            )),
            Some(Exchange::Exported(count)) => {
                Notification::info(i18n::tr!("code_templates.exported", count = *count))
            }
            Some(Exchange::Failed(why)) => Notification::error(i18n::tr!(
                "code_templates.exchange_failed",
                why = super::failure_text(why).as_str()
            )),
        };
        self.exchanging.told.push(told);
        self.store.send(ManagerMessage::Seen);
        self.store.drain();
    }

    /// What a drop of `paths` over the tab does: one templates' file, imported into the
    /// global templates (none while a question is asked).
    pub(super) fn droppable(&self, paths: &[std::path::PathBuf]) -> Option<FilesTaken> {
        let [path] = paths else { return None };
        let ours = path.extension().is_some_and(|e| e == code_templates_domain::EXTENSION);
        (ours && self.asking().is_none()).then(|| FilesTaken {
            icon: "download",
            title: i18n::t("code_templates.drop_title"),
            lines: vec![i18n::t("code_templates.drop_detail")],
        })
    }

    /// What's to be told, taken.
    pub(super) fn take_told(&mut self) -> Vec<Notification> {
        std::mem::take(&mut self.exchanging.told)
    }
}
