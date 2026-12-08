//! The keys and the mouse as a view gets them: a pressed key with its modifiers, the editing keys, the cursor it asks for.

use super::*;

/// A key as pressed, for a view taking the whole keyboard ([`Viewer::takes_keyboard`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressedKey {
    Char(char),
    Enter,
    Backspace,
    Tab,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    /// F1–F12.
    F(u8),
}

/// A key press and the modifiers held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub key: PressedKey,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl KeyPress {
    /// The editing key it is and how far it reaches (by word: ⌥ on macOS, Ctrl elsewhere;
    /// ⇧ held), as the editing keys reach a view that doesn't take the keyboard. `None`:
    /// not an editing key (a character, a function key).
    pub fn viewer_key(self) -> Option<(ViewerKey, crate::tools::panel::KeyReach)> {
        let key = match self.key {
            PressedKey::Enter => ViewerKey::Enter,
            PressedKey::Backspace => ViewerKey::Backspace,
            PressedKey::Delete => ViewerKey::Delete,
            PressedKey::Tab => ViewerKey::Tab,
            PressedKey::Escape => ViewerKey::Escape,
            PressedKey::Up => ViewerKey::Up,
            PressedKey::Down => ViewerKey::Down,
            PressedKey::Left => ViewerKey::Left,
            PressedKey::Right => ViewerKey::Right,
            PressedKey::Home => ViewerKey::Home,
            PressedKey::End => ViewerKey::End,
            PressedKey::PageUp => ViewerKey::PageUp,
            PressedKey::PageDown => ViewerKey::PageDown,
            PressedKey::Char(_) | PressedKey::Insert | PressedKey::F(_) => return None,
        };
        let word = if cfg!(target_os = "macos") { self.alt } else { self.ctrl };
        // ⇧ as the app passes it: extending a selection, ⇧↵ / ⇧⇥ backwards.
        Some((key, crate::tools::panel::KeyReach { word, extend: self.shift }))
    }
}

/// An editing key for viewers that receive text (search, editing on the canvas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerKey {
    Backspace,
    Delete,
    Enter,
    Tab,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

/// A cursor a viewer asks for over one of its parts (otherwise: the pointer over a link,
/// the arrow elsewhere).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerCursor {
    /// The plain arrow: nothing to click or select there.
    Arrow,
    Pointer,
    /// Over text that can be selected (an I-beam).
    Text,
    /// A separator between columns.
    ResizeHorizontal,
    /// A separator between rows (dragged up and down).
    ResizeVertical,
}

/// The modifiers held with a mouse press in a view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PressMods {
    pub shift: bool,
    /// ⌘ on macOS, Ctrl elsewhere.
    pub primary: bool,
    pub alt: bool,
}

/// What a view does with files dragged over it from the system ([`Viewer::takes_files`]):
/// the card's icon, title and lines under it, as the app's own drop card says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesTaken {
    pub icon: &'static str,
    pub title: String,
    pub lines: Vec<String>,
}
