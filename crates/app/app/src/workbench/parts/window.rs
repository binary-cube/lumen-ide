//! More of the workbench's parts that go together (see the parent).

use super::super::*;

/// How the window draws its text and files: the code's font, the files' icons, the icon set.
pub(in crate::workbench) struct Look {
    pub(in crate::workbench) code_font: FontFamily,
    /// The files' icons by name (the tabs', the breadcrumbs', the status bar's).
    pub(in crate::workbench) file_icons: FileIcons,
    pub(in crate::workbench) icons: Arc<Icons>,
}

impl std::fmt::Debug for Look {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Look").finish_non_exhaustive()
    }
}

/// The windows over the editor that the app holds itself: a module's modal, the dialogs, Search Everywhere.
#[derive(Default)]
pub(in crate::workbench) struct OverEditor {
    /// A module's view in a modal window (a wizard).
    pub(in crate::workbench) modal: Option<overlays::modal::ModalView>,
    /// The open dialog and its answer.
    pub(in crate::workbench) dialogs: overlays::dialogs::Dialogs,
    /// The view over every window this one shows, or was asked to ([`everywhere`]).
    pub(in crate::workbench) everywhere: everywhere::Everywhere,
}

impl std::fmt::Debug for OverEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OverEditor").finish_non_exhaustive()
    }
}

/// What the app gave the window: its waker, its clipboard's reader.
#[derive(Default)]
pub(in crate::workbench) struct FromApp {
    pub(in crate::workbench) waker: Option<Waker>,
    pub(in crate::workbench) clipboard: Option<ClipboardReader>,
}

impl std::fmt::Debug for FromApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FromApp").finish_non_exhaustive()
    }
}
