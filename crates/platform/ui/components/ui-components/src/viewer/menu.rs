//! A view's menu rows and how they look, and what it says it holds.

use super::*;

/// A row of a view's right-click menu ([`Viewer::context_menu`]): shown by the app as its
/// own menus are; the chosen row's id comes back to the view as a [`Viewer::command`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewMenuEntry {
    Item {
        /// What the view is sent ([`Viewer::command`]).
        id: String,
        label: String,
        /// As the system shows it (`⌘C`).
        shortcut: Option<String>,
        icon: Option<&'static str>,
        /// How it stands: greyed out, checked, a color in its icon's place.
        look: RowLook,
    },
    /// A row opening more rows beside it.
    Submenu {
        label: String,
        icon: Option<&'static str>,
        entries: Vec<ViewMenuEntry>,
    },
    Separator,
}

/// How a menu's row stands, beside what it says: greyed out (shown, never run: what isn't
/// offered here yet), checked (a ✓ at its end: the choice made), a color drawn as a dot in
/// its icon's place (`0xRRGGBB`: a label's color), in the danger color (what can't be
/// undone: a removal), the keys of a command shown at its end (the user's, as they are now).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RowLook {
    pub disabled: bool,
    pub checked: bool,
    pub swatch: Option<u32>,
    pub danger: bool,
    /// The command whose keys it shows (its id): the app fills them from the keymap as the
    /// menu opens, so a row doing what a command does shows the keys it really has.
    pub keys_of: Option<&'static str>,
}

impl ViewMenuEntry {
    pub fn item(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Item {
            id: id.into(),
            label: label.into(),
            shortcut: None,
            icon: None,
            look: RowLook::default(),
        }
    }

    /// The same row greyed out when `disabled` (shown, never run).
    pub fn disabled_if(mut self, disabled: bool) -> Self {
        if let Self::Item { look, .. } = &mut self {
            look.disabled = disabled;
        }
        self
    }

    /// The same row with a ✓ at its end when `checked`.
    pub fn checked_if(mut self, checked: bool) -> Self {
        if let Self::Item { look, .. } = &mut self {
            look.checked = checked;
        }
        self
    }

    /// The same row in the danger color when `danger` (what can't be undone: a removal).
    pub fn danger_if(mut self, danger: bool) -> Self {
        if let Self::Item { look, .. } = &mut self {
            look.danger = danger;
        }
        self
    }

    /// The same row with a dot of color `rgb` (`0xRRGGBB`) in its icon's place.
    pub fn with_swatch(mut self, rgb: u32) -> Self {
        if let Self::Item { look, .. } = &mut self {
            look.swatch = Some(rgb);
        }
        self
    }

    /// A row opening `entries` beside it.
    pub fn submenu(label: impl Into<String>, entries: Vec<ViewMenuEntry>) -> Self {
        Self::Submenu { label: label.into(), icon: None, entries }
    }

    /// The same row with an icon.
    pub fn with_icon(mut self, name: &'static str) -> Self {
        match &mut self {
            Self::Item { icon, .. } | Self::Submenu { icon, .. } => *icon = Some(name),
            Self::Separator => {}
        }
        self
    }

    /// The same row showing the keys `command` has now (the app reads them from the keymap):
    /// never a key written here that the user may have changed.
    pub fn with_keys_of(mut self, command: &'static str) -> Self {
        if let Self::Item { look, .. } = &mut self {
            look.keys_of = Some(command);
        }
        self
    }

    /// The same row with its keys shown.
    pub fn with_shortcut(mut self, keys: impl Into<String>) -> Self {
        if let Self::Item { shortcut, .. } = &mut self {
            *shortcut = Some(keys.into());
        }
        self
    }
}

/// What a view holds, for the Task Manager (on its module's row).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewMemory {
    /// Memory (bytes): decoded images, what it laid out.
    pub ram: u64,
    /// GPU memory (bytes): the textures it uploaded.
    pub gpu: u64,
}
