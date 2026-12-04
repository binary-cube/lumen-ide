//! The system's menus: the menu bar's rows, the app icon's menu, the sign it shows.

use super::*;

/// A top-level menu (e.g. "File"). On macOS, the first menu becomes the app menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub title: String,
    pub items: Vec<MenuItem>,
    /// The app's window list (macOS adds the open windows to it, and to the Dock's menu).
    pub windows: bool,
    /// Its icon (a name from the app's set), where the app draws its menus (the menu
    /// drawer); the native menu bar ignores it.
    pub icon: Option<&'static str>,
    /// The Help menu (macOS puts its search over every menu's rows in it).
    pub help: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    Command {
        /// Identifier sent back in [`PlatformEvent::Command`].
        id: String,
        label: String,
        /// Shortcut, e.g. `"CmdOrCtrl+Shift+O"`.
        shortcut: Option<String>,
        /// Icon on the left (context menus).
        icon: Option<MenuIcon>,
    },
    Separator,
    /// A row opening more rows.
    Submenu {
        title: String,
        /// Its icon (a name from the app's set), where the app draws its menus (the menu
        /// drawer); the native menu bar ignores it.
        icon: Option<&'static str>,
        items: Vec<MenuItem>,
    },
    /// A row the system makes and runs itself (its keys the system's), labeled `label`:
    /// only in the native menu bar (macOS); where the app draws its menus it's left out.
    Native {
        item: NativeItem,
        label: String,
    },
}

/// The rows the system makes (macOS' application and Window menus).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NativeItem {
    /// The Services submenu.
    Services,
    /// Hide the app (⌘H).
    Hide,
    /// Hide the other apps (⌥⌘H).
    HideOthers,
    /// Show every app again.
    ShowAll,
    /// Minimize the window (⌘M).
    Minimize,
    /// Zoom the window (as its title bar's green button does with ⌥).
    Zoom,
    /// Every window of the app to the front.
    BringAllToFront,
}

/// The app icon's menu: its recent projects, under a title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconMenu {
    pub title: String,
    pub projects: Vec<IconProject>,
}

/// The app's sign outside its windows while something holds (the computer kept awake): an
/// icon by the system's clock (macOS' menu bar, Windows' notification area) with its menu,
/// and a mark on the app's icon (macOS' Dock badge, Windows' taskbar overlay).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemSign {
    pub tooltip: String,
    /// Square. macOS draws it as a template (in the menu bar's color, from its alpha);
    /// Windows as it is.
    pub icon: MenuIcon,
    /// The mark on the app's icon (macOS' Dock, Windows' taskbar buttons): square, drawn as
    /// it is (a round mark, the sign's icon in it).
    pub badge: MenuIcon,
    /// Its menu's rows ([`MenuItem::command`]: the ids come back as
    /// [`PlatformEvent::Command`]); a row with the id [`SHOW_APP`] brings the app to the front.
    pub menu: Vec<MenuItem>,
}

/// The id of [`SystemSign::menu`]'s row that brings the app's windows to the front (the
/// platform answers it).
pub const SHOW_APP: &str = "system-sign.show";

/// A project in the app icon's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconProject {
    pub label: String,
    pub path: PathBuf,
    /// Sent as [`PlatformEvent::Command`] when chosen (where the menu is the app's own).
    pub command: String,
}

/// Icon of a menu item: RGBA pixels (non-premultiplied), `width`×`height`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuIcon {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl MenuItem {
    pub fn command(id: &str, label: &str, shortcut: Option<&str>) -> Self {
        Self::Command {
            id: id.into(),
            label: label.into(),
            shortcut: shortcut.map(Into::into),
            icon: None,
        }
    }

    /// The same item, with an icon.
    pub fn with_icon(mut self, new: Option<MenuIcon>) -> Self {
        if let Self::Command { icon, .. } = &mut self {
            *icon = new;
        }
        self
    }
}
