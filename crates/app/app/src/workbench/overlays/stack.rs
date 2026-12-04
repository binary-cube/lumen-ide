//! The overlays as a contract: each window over the editor (settings, project search, the
//! projects list, About, a dialog, a module's modal view, the pickers, the menus) is an
//! [`OverlaySlot`] — what it is (modal or popover), whether it's open, and what it does
//! with the keys, the text, a click, the mouse, the scroll and its paint. The defaults are
//! the common behavior; each overlay overrides only what it does differently.
//!
//! [`Overlay::ALL`] is the stack, topmost first: the order they're drawn in (reversed) and
//! the order they get input in, by construction. It's what's open — nothing to keep in sync
//! or clean up: a closed overlay simply isn't in it. A key goes down the open ones until one
//! keeps it (a modal always does: nothing behind it gets anything, `CLAUDE.md`), then down
//! the focus chain (a side panel, the bottom panel, a view, the editor), where each part
//! uses it or lets it go on. Closing a modal leaves the focus where it was before it.
//!
//! A floating overlay ([`OverlaySlot::floats`]: the notifications) is drawn over all of
//! them but is never the one on top: it never has the keyboard and blocks nothing — only a
//! click, the mouse or the scroll on its own area reaches it.

mod dialogs;
mod menus;

use super::super::*;
use dialogs::*;
use menus::*;
use render_api::Scene;
use ui_workbench::Painter;

/// What an overlay is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::workbench) enum OverlayKind {
    /// Nothing behind it gets keys, text, commands, scroll or hover; only ×, Esc or its
    /// buttons close it.
    Modal,
    /// A small window over its place (a menu, a picker): it has the keyboard, a click
    /// outside closes it, the scroll goes to what's under the mouse.
    Popover,
}

/// The contract of a window over the editor. Every method gets the workbench (the overlays
/// are its fields; what they do reaches the rest of it).
pub(in crate::workbench) trait OverlaySlot: Sync {
    fn kind(&self, _wb: &Workbench) -> OverlayKind {
        OverlayKind::Modal
    }

    fn is_open(&self, wb: &Workbench) -> bool;

    /// It floats over everything (the notifications): never the overlay on top — it never
    /// has the keyboard and blocks nothing; only what falls on its own area
    /// ([`Self::holds`]) reaches it, modals open or not.
    fn floats(&self, _wb: &Workbench) -> bool {
        false
    }

    /// Whether `p` is on a floating overlay's own area.
    fn holds(&self, _wb: &Workbench, _p: Point) -> bool {
        false
    }

    /// A floating overlay's own area, while it shows (what's under it that the app can't
    /// draw over — a page of the system's web engine — is hidden while they meet).
    fn area(&self, _wb: &Workbench) -> Option<kernel::Rect> {
        None
    }

    /// It replaces the empty screen while open (the floating ones don't).
    fn covers_home(&self, wb: &Workbench) -> bool {
        self.kind(wb) == OverlayKind::Modal
    }

    /// A key; `true` if it was used. Nothing under it gets the key, unless it
    /// [passes](Self::passes) it on.
    fn key(&self, _wb: &mut Workbench, _text: &mut TextSystem, _key: EditKey) -> bool {
        false
    }

    /// Esc with a search typed in it: the search is cleared (`true`) and the window stays;
    /// the next Esc closes it. Without a search (the default), Esc goes to [`Self::key`].
    fn clear_query(&self, _wb: &mut Workbench) -> bool {
        false
    }

    /// A popover may let a key go on to what's under it (the next overlay, then what has
    /// the keyboard); a modal never does — the stack doesn't ask it.
    fn passes(&self, _wb: &Workbench, _key: &EditKey) -> bool {
        false
    }

    /// Typed text; `true` if it was used.
    fn text(&self, _wb: &mut Workbench, _text: &mut TextSystem, _typed: &str) -> bool {
        false
    }

    /// A click anywhere while it's on top (outside it too).
    fn click(
        &self,
        _wb: &mut Workbench,
        _text: &mut TextSystem,
        (_p, _clicks): (Point, u32),
    ) -> MouseResult {
        MouseResult::None
    }

    /// The mouse moved: whether to redraw, and the cursor.
    fn hover(&self, _wb: &mut Workbench, _p: Point) -> (bool, CursorIcon) {
        (false, CursorIcon::Default)
    }

    /// The tooltip of what it holds under the mouse (the only one shown while it's open:
    /// nothing behind it gives one). None by default.
    fn tooltip_at(&self, _wb: &Workbench, _p: Point) -> Option<ui_workbench::Tip> {
        None
    }

    /// A scroll: `Some(redraw)` if it takes it; `None` lets it reach what's under the mouse
    /// (a popover's default).
    fn scroll(&self, wb: &mut Workbench, _dx: f32, _dy: f32) -> Option<bool> {
        match self.kind(wb) {
            OverlayKind::Modal => Some(false),
            OverlayKind::Popover => None,
        }
    }

    /// When something of it waits for the mouse to rest (a card about to show, a menu's
    /// category the mouse lingers on): one redraw then; open or not yet. `None` by default.
    fn rest_deadline(&self, _wb: &Workbench) -> Option<std::time::Instant> {
        None
    }

    /// The mouse pressed somewhere else (a popover that goes then: the editor's cards);
    /// nothing by default.
    fn press_elsewhere(&self, _wb: &mut Workbench) {}

    /// The wheel turned somewhere else; nothing by default.
    fn scroll_elsewhere(&self, _wb: &mut Workbench) {}

    /// A press of its own is held (the mouse's moves must reach [`Self::drag`]); `false` by
    /// default.
    fn held(&self, _wb: &mut Workbench) -> bool {
        false
    }

    /// The mouse moved while a press of its own is held (a scrollbar's thumb, a slider, a
    /// view's drag): `Some(redraw)` if it holds one; `None` (the default): nothing held here,
    /// the move goes on to what's under it.
    fn drag(&self, _wb: &mut Workbench, _text: &mut TextSystem, _p: Point) -> Option<bool> {
        None
    }

    /// The mouse let go: `Some(redraw)` if it held something (what a release decides is
    /// acted on); `None` (the default): nothing held here.
    fn release(&self, _wb: &mut Workbench, _text: &mut TextSystem) -> Option<bool> {
        None
    }

    /// Draws it (called every frame, open or not: a closing one may still fade out).
    fn paint(&self, wb: &mut Workbench, text: &mut TextSystem, scene: &mut Scene);

    fn animating(&self, wb: &Workbench) -> bool;

    /// When it next needs a frame at its own pace (a scrollbar fading in or out), instead
    /// of frames meanwhile; `None` (the default): nothing of its own counts down.
    fn frame_deadline(&self, _wb: &Workbench) -> Option<std::time::Instant> {
        None
    }

    /// It has a text field with the keyboard: it takes the clipboard commands, and the
    /// cursor keys it doesn't use itself (←→, a word, Home / End) move in the field.
    fn has_input(&self, _wb: &Workbench) -> bool {
        false
    }

    /// Its text field with the keyboard, when the app edits it (the clipboard, the cursor
    /// keys, a click's caret); `None` (the default): none, or the view edits its own.
    fn input<'a>(&self, _wb: &'a Workbench) -> Option<&'a ui_kit::TextInput> {
        None
    }

    /// [`Self::input`], to change it.
    fn input_mut<'a>(&self, _wb: &'a mut Workbench) -> Option<&'a mut ui_kit::TextInput> {
        None
    }

    /// What it has selected, when it answers the clipboard itself (a module's view: its
    /// field's or its own selection, never what's behind it): `Some` (perhaps nothing
    /// selected); `None` (the default): it doesn't.
    fn selected_text(&self, _wb: &Workbench) -> Option<Option<String>> {
        None
    }

    /// An edit command (`undo`, `redo`, `cut`, `select_all`) for its own field or view:
    /// `Some(used)` if it takes it; `None` (the default): it doesn't.
    fn edit_command(&self, _wb: &mut Workbench, _id: &str) -> Option<bool> {
        None
    }

    /// Text pasted while it's on top: `Some(used)` if it takes it (its view decides);
    /// `None` (the default): what's under it does.
    fn paste(&self, _wb: &mut Workbench, _text: &mut TextSystem, _line: &str) -> Option<bool> {
        None
    }

    /// Its work isn't done yet (a spinner turns); `false` by default.
    fn loading(&self, _wb: &Workbench) -> bool {
        false
    }
}

/// The cursor over something clickable or not.
fn pointer_if(clickable: bool) -> CursorIcon {
    if clickable { CursorIcon::Pointer } else { CursorIcon::Default }
}

impl Workbench {
    /// When each window over the editor next wants a frame at its own pace (a scrollbar
    /// fading, a notification's ring, a modal view's scene, a settings card's picture), by
    /// its name (a profile recording says whose); none at rest.
    pub fn overlays_due(&self) -> impl Iterator<Item = (&'static str, std::time::Instant)> + '_ {
        Overlay::ALL
            .into_iter()
            .filter(|o| self.overlay_is_open(*o))
            .filter_map(|o| Some((o.name(), o.slot().frame_deadline(self)?)))
    }

    /// The mouse pressed or the wheel turned at `p`: each window over the editor not under
    /// it is told, open or about to open (a card waiting for its delay goes too).
    pub(in crate::workbench) fn elsewhere(&mut self, p: Point, press: bool) {
        for o in Overlay::ALL {
            let slot = o.slot();
            if slot.is_open(self) && slot.holds(self, p) {
                continue;
            }
            if press {
                slot.press_elsewhere(self);
            } else {
                slot.scroll_elsewhere(self);
            }
        }
    }

    /// The overlays a key goes through, topmost first: the open ones, down to the first
    /// that keeps it (`None`: all let it go on, to what has the keyboard).
    pub(in crate::workbench) fn overlay_for_key(&self, key: &EditKey) -> Option<Overlay> {
        Overlay::ALL
            .into_iter()
            .filter(|o| !o.slot().floats(self) && self.overlay_is_open(*o))
            .find(|o| {
                let slot = o.slot();
                slot.kind(self) == OverlayKind::Modal || !slot.passes(self, key)
            })
    }
}

impl Overlay {
    /// Its name where one is said (a profile recording's frame askers).
    pub(in crate::workbench) fn name(self) -> &'static str {
        match self {
            Overlay::CodeHover => "code-hover",
            Overlay::Completion => "completion",
            Overlay::ParamHint => "param-hint",
            Overlay::FileDrop => "file-drop",
            Overlay::Toasts => "toast",
            Overlay::Hint => "hint",
            Overlay::StatusPopover => "status-popover",
            Overlay::MenuDrawer => "menu-drawer",
            Overlay::ContextMenu => "context-menu",
            Overlay::DropdownList => "dropdown-list",
            Overlay::ChoiceMenu => "choice-menu",
            Overlay::Dialog => "dialog",
            Overlay::ModalView => "modal-view",
            Overlay::About => "about",
            Overlay::Settings => "settings",
            Overlay::ProjectsMenu => "projects-menu",
            Overlay::ResourcePills => "resource-pills",
        }
    }

    /// The overlay's behavior.
    pub(in crate::workbench) fn slot(self) -> &'static dyn OverlaySlot {
        match self {
            Overlay::CodeHover => &super::super::editor::popups::CodeHoverSlot,
            Overlay::Completion => &super::super::editor::popups::CompletionSlot,
            Overlay::ParamHint => &super::super::editor::popups::ParamHintSlot,
            Overlay::FileDrop => &super::super::files::drop::FileDropSlot,
            Overlay::Toasts => &super::super::overlays::toasts::ToastsSlot,
            Overlay::Hint => &super::super::overlays::hints::HintSlot,
            Overlay::StatusPopover => &super::super::status::StatusPopoverSlot,
            Overlay::MenuDrawer => &super::super::menus::drawer::MenuDrawerSlot,
            Overlay::ContextMenu => &ContextMenuSlot,
            Overlay::DropdownList => &DropdownListSlot,
            Overlay::ChoiceMenu => &ChoiceMenuSlot,
            Overlay::Dialog => &DialogSlot,
            Overlay::ModalView => &ModalViewSlot,
            Overlay::About => &AboutSlot,
            Overlay::Settings => &SettingsSlot,
            Overlay::ProjectsMenu => &ProjectsMenuSlot,
            Overlay::ResourcePills => &super::super::status::ResourcePillsSlot,
        }
    }
}

// ─── The menus ───
