//! The keys and the mouse as the platform gives them: modifiers, named keys, a key's event, buttons, the wheel.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Cmd on macOS, the Windows / Super key elsewhere.
    pub meta: bool,
}

impl Modifiers {
    /// Primary modifier for shortcuts: Cmd on macOS, Ctrl elsewhere.
    pub fn primary(&self) -> bool {
        if cfg!(target_os = "macos") { self.meta } else { self.ctrl }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NamedKey {
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Insert,
    Space,
    F(u8),
    /// A modifier pressed or let go alone (a page sees its own key: draw.io readies its
    /// clipboard as ⌘ / Ctrl goes down); never a shortcut of the app's.
    Shift,
    Control,
    Alt,
    /// Cmd on macOS, the Windows / Super key elsewhere.
    Meta,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Named(NamedKey),
    /// Character produced by the key, taking the layout into account (e.g. `"a"`, `"ă"`).
    Character(String),
    Unidentified,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyEvent {
    pub key: Key,
    pub pressed: bool,
    pub repeat: bool,
    pub modifiers: Modifiers,
    /// Text to insert, if the key produces text.
    pub text: Option<String>,
    /// The key is on the numeric keypad (its + and − are shortcuts of their own).
    pub numpad: bool,
    /// Where the key is, as the character its place gives on a US layout (`a` for the
    /// key left of `s`, whatever the layout writes there): what web pages' key codes are
    /// named by. `None`: a key with no such place (a named key, the keypad) or unknown.
    pub physical: Option<char>,
}

impl KeyEvent {
    /// A modifier pressed or let go alone (Shift, Ctrl, Alt, ⌘).
    pub fn is_modifier(&self) -> bool {
        matches!(
            self.key,
            Key::Named(NamedKey::Shift | NamedKey::Control | NamedKey::Alt | NamedKey::Meta)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrollDelta {
    /// Mouse wheel: number of lines.
    Lines { x: f32, y: f32 },
    /// Trackpad: physical pixels, already smoothed by the system.
    Pixels { x: f32, y: f32 },
}
