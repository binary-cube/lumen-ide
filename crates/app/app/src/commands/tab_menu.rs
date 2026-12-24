//! An editor tab's context menu, and the rows modules list in menus (grouped, with their
//! icons).

use super::*;

/// The rows modules list in menus: their ids and icons.
// process-wide: what the modules contributed, set once when they load.
pub(super) static LISTED: std::sync::RwLock<Vec<(&'static str, Option<&'static str>)>> =
    std::sync::RwLock::new(Vec::new());

/// The modules' listed rows (their ids, their icons), as they contributed them.
pub fn set_listed(listed: Vec<(&'static str, Option<&'static str>)>) {
    if let Ok(mut list) = LISTED.write() {
        merge_by(&mut list, listed, |(label, _)| *label);
    }
}

/// `items` as submenu `label` (inline when there's one; nothing when there's none): for rows
/// whose own labels say what they do ("Close Tab").
pub fn group(
    label: String,
    icon: Option<&'static str>,
    items: Vec<MenuItem>,
) -> Vec<ui_workbench::MenuEntry> {
    let entries = menu_entries(items);
    let commands = entries.iter().filter(|e| !matches!(e, ui_workbench::MenuEntry::Separator));
    match commands.count() {
        0 => Vec::new(),
        1 => entries
            .into_iter()
            .filter(|e| !matches!(e, ui_workbench::MenuEntry::Separator))
            .collect(),
        _ => vec![ui_workbench::MenuEntry::Submenu { label, icon, entries }],
    }
}

/// `items` as submenu `label` however few (nothing when there's none): for rows that only
/// name what they act on (a tab's title under "Compare with ›"), meaningless alone.
pub fn submenu(
    label: String,
    icon: Option<&'static str>,
    items: Vec<MenuItem>,
) -> Vec<ui_workbench::MenuEntry> {
    let entries = menu_entries(items);
    if entries.iter().all(|e| matches!(e, ui_workbench::MenuEntry::Separator)) {
        return Vec::new();
    }
    vec![ui_workbench::MenuEntry::Submenu { label, icon, entries }]
}

/// What a tab's context menu depends on: the tab count and the tab's state.
#[derive(Debug, Clone, Copy)]
pub struct TabMenuState {
    pub count: usize,
    pub has_path: bool,
    pub in_project: bool,
    pub pinned: bool,
    pub can_reopen: bool,
    /// The tab can be locked (read-only): whether it is (`None`: it can't be).
    pub locked: Option<bool>,
    /// Its view can be renamed (a session's terminal): no file's rows, its own rename.
    pub renamable: bool,
    /// Its group's provisional tab (plan 117): "Keep Tab Open" offered.
    pub provisional: bool,
}

/// A tab's context menu: Close › (this tab, the others…), the path, Split ›, Compare
/// with › (`compare`: the other tabs, the clipboard), the tab's own actions, revealing it.
/// Each command carries the tab's document (`@doc`).
pub fn tab_context_menu(
    (tab, doc): (usize, u64),
    state: TabMenuState,
    (file_manager, compare): (&str, Vec<MenuItem>),
) -> Vec<ui_workbench::MenuEntry> {
    // A renamable view's tab has a name, not a file.
    let has_path = state.has_path && !state.renamable;
    use ui_workbench::MenuEntry::Separator;
    let mut entries = group(i18n::t("menu.close"), Some("x"), close_items(doc, (tab, state.count)));
    if has_path {
        entries.push(Separator);
        entries.extend(menu_entries(vec![
            doc_item(doc, COPY_PATH, &label(COPY_PATH)),
            doc_item(doc, COPY_PATH_MENU, &label(COPY_PATH_MENU)),
        ]));
        entries.push(Separator);
        entries.extend(group(
            i18n::t("menu.split"),
            Some("view-split"),
            split_items(doc, state.count),
        ));
        entries.extend(submenu(i18n::t("menu.compare_with"), Some("compare"), compare));
    }
    entries.push(Separator);
    entries.extend(menu_entries(own_items(doc, &state, has_path)));
    if has_path {
        entries.push(Separator);
        let mut reveal = vec![doc_item(doc, REVEAL_IN_FILE_MANAGER, file_manager)];
        if state.in_project {
            reveal.push(doc_item(doc, REVEAL_IN_PROJECT, &label(REVEAL_IN_PROJECT)));
        }
        reveal.push(MenuItem::Separator);
        reveal.push(doc_item(doc, TAB_RENAME, &label(TAB_RENAME)));
        entries.extend(menu_entries(reveal));
    }
    entries
}

/// A command of the tab's menu, carrying its document (`@doc`), with its first shortcut.
fn doc_item(doc: u64, id: CommandId, label: &str) -> MenuItem {
    let shortcuts = crate::keymaps::shortcuts(id);
    MenuItem::command(&format!("{}@{doc}", id.0), label, shortcuts.first().map(String::as_str))
}

/// Every close under Close › (this one alone when it's the only tab; to the left, to the
/// right only where there are tabs there).
fn close_items(doc: u64, (tab, count): (usize, usize)) -> Vec<MenuItem> {
    let mut closes = vec![doc_item(doc, TAB_CLOSE, &label(TAB_CLOSE))];
    if count <= 1 {
        return closes;
    }
    closes.push(doc_item(doc, TAB_CLOSE_OTHERS, &label(TAB_CLOSE_OTHERS)));
    closes.push(MenuItem::Separator);
    if tab > 0 {
        closes.push(doc_item(doc, TAB_CLOSE_LEFT, &label(TAB_CLOSE_LEFT)));
    }
    if tab + 1 < count {
        closes.push(doc_item(doc, TAB_CLOSE_RIGHT, &label(TAB_CLOSE_RIGHT)));
    }
    closes.push(MenuItem::Separator);
    closes.push(doc_item(doc, TAB_CLOSE_SAVED, &label(TAB_CLOSE_SAVED)));
    closes.push(doc_item(doc, TAB_CLOSE_ALL, &label(TAB_CLOSE_ALL)));
    closes
}

/// Split ›: the file also opens in the new group (or moves there, if there are other tabs).
fn split_items(doc: u64, count: usize) -> Vec<MenuItem> {
    let mut splits = vec![doc_item(doc, SPLIT_RIGHT, &label(SPLIT_RIGHT))];
    if count > 1 {
        splits.push(doc_item(doc, SPLIT_MOVE_RIGHT, &label(SPLIT_MOVE_RIGHT)));
    }
    splits.push(doc_item(doc, SPLIT_DOWN, &label(SPLIT_DOWN)));
    if count > 1 {
        splits.push(doc_item(doc, SPLIT_MOVE_DOWN, &label(SPLIT_MOVE_DOWN)));
    }
    splits
}

/// The tab's own actions: keeping it open (a provisional one), pinning, renaming (a view
/// with a name), locking (only where it can be), a new window (a file's), reopening a closed
/// tab.
fn own_items(doc: u64, state: &TabMenuState, has_path: bool) -> Vec<MenuItem> {
    let mut own = Vec::new();
    if state.provisional {
        own.push(doc_item(doc, TAB_KEEP, &label(TAB_KEEP)));
    }
    let pin =
        if state.pinned { localized("command.unpin_tab", "Unpin Tab") } else { label(TAB_PIN) };
    own.push(doc_item(doc, TAB_PIN, &pin));
    if state.renamable {
        own.push(doc_item(doc, TAB_RENAME, &localized("command.rename_tab", "Rename Tab…")));
    }
    // Lock (Read-only) / Unlock.
    if let Some(locked) = state.locked {
        let lock = if locked {
            localized("command.unlock_tab", "Unlock")
        } else {
            localized("command.lock_tab", "Lock (Read-only)")
        };
        own.push(doc_item(doc, TOGGLE_READ_ONLY, &lock));
    }
    if has_path {
        own.push(doc_item(doc, TAB_NEW_WINDOW, &label(TAB_NEW_WINDOW)));
    }
    if state.can_reopen {
        let shortcuts = crate::keymaps::shortcuts(REOPEN_CLOSED_TAB);
        let shortcut = shortcuts.first().map(String::as_str);
        own.push(MenuItem::command(REOPEN_CLOSED_TAB.0, &label(REOPEN_CLOSED_TAB), shortcut));
    }
    own
}
