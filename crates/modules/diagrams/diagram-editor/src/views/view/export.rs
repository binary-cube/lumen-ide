//! The page exported (its right-click menu on the sheet: "Export as SVG… / PNG…"): where to
//! is asked with the system's "Save As" dialog, the page drawn in draw.io's colors, written
//! on a worker (with a text system of its own, let go when it's done); the user told how
//! it went.

use std::path::{Path, PathBuf};

use i18n::{t, tr};
use ui_components::{AppRequest, ViewMenuEntry, ViewerAction};
use workbench_model::Notification;

use super::DiagramView;
use crate::application::diagram_file::{Export, FileMessage};
use crate::export::Format;

impl DiagramView {
    /// The sheet's menu with nothing chosen: the exports.
    pub(super) fn export_menu(&self) -> Option<Vec<ViewMenuEntry>> {
        self.diagram.as_ref()?;
        Some(vec![
            ViewMenuEntry::item("export:svg", t("diagram_editor.export_svg")),
            ViewMenuEntry::item("export:png", t("diagram_editor.export_png")),
        ])
    }

    /// The name offered: the file's, with the page's when it has several.
    fn export_name(&self, format: Format) -> String {
        let stem =
            self.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let pages = self.diagram.as_ref().map(|d| &d.doc.pages);
        let page = pages
            .filter(|p| p.len() > 1)
            .and_then(|p| p.get(self.page))
            .map(|p| p.name().to_owned());
        let name = match page {
            Some(page) => format!("{stem}-{}", page.replace(['/', '\\', ':'], "-")),
            None => stem,
        };
        format!("{name}.{}", format.extension())
    }

    /// An export's commands: asking where, then the path chosen. `None`: not one of them.
    pub(super) fn export_command(&mut self, id: &str) -> Option<bool> {
        let format = match id {
            "export:svg" => Some(Format::Svg),
            "export:png" => Some(Format::Png),
            _ => None,
        };
        if let Some(format) = format {
            if self.diagram.is_none() {
                return Some(false);
            }
            self.export_as = Some(format);
            let start = self.path.parent().map(Path::to_path_buf);
            let name = self.export_name(format);
            self.action = Some(ViewerAction::Request(AppRequest::PickSavePath { start, name }));
            return Some(true);
        }
        let to = id.strip_prefix("picked-save:")?;
        let format = self.export_as.take()?;
        let page = self.diagram.as_ref()?.doc.pages.get(self.page)?.clone();
        let to = PathBuf::from(to);
        self.file.set_waker(&Some(self.waker.waker()));
        self.file.send(FileMessage::Export(Export { page, format, to }));
        self.file.drain();
        Some(true)
    }

    /// An export done: the user told. `true` if one was.
    pub(super) fn take_exported(&mut self) -> bool {
        self.file.drain();
        let all = self.file.model().exported.get();
        let done: Vec<_> = all.get(self.exports_taken..).unwrap_or_default().to_vec();
        self.exports_taken = all.len();
        if done.is_empty() {
            return false;
        }
        self.notices.extend(done.into_iter().map(|done| match done {
            Ok(path) => {
                let name =
                    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                Notification::success(tr!("diagram_editor.exported", name = name))
            }
            Err(reason) => {
                Notification::error(tr!("diagram_editor.export_failed", reason = reason))
            }
        }));
        true
    }
}
