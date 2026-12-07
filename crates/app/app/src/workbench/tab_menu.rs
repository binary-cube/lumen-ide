//! A tab's right-click menu, made from what the workbench holds (plan 108): the app's rows
//! for tabs, "Compare With ›" from the modules, "Open As ›", the view's own rows (and, for a
//! view about a domain, that domain's own actions), then the modules' menus for the file (a
//! project's file only, never a module's view). The window only shows it; tests read it as every other menu.

use platform_api::MenuItem;
use workbench_model::{MenuPlace, MenuSection};

use super::Workbench;
use crate::commands as cmd;

impl Workbench {
    /// Tab `tab`'s menu, the system's file manager named `file_manager` (its Reveal row). The
    /// menu's target becomes the tab's file (the modules' rows act on it), or nothing.
    pub fn tab_menu(&mut self, tab: usize, file_manager: &str) -> Vec<ui_workbench::MenuEntry> {
        let path = self.tab_path(tab);
        let in_project =
            path.is_some() && self.tab_relative_path(tab).is_some_and(|p| p.is_relative());
        // A module's view (a folder's sizes, a log): not a file, so the files' menus (Git ›,
        // Local History ›) aren't its.
        let is_file = !self.tab_shows_module_view(tab);
        // Told before the rows are asked (their needs and `enabled` read it): the tab's file,
        // in the project or not; a tab with none acts on nothing (never what's chosen
        // elsewhere). The modules' menus for a file come only for the project's (below).
        match &path {
            Some(path) => self.set_menu_target(Some(path.clone())),
            None => {
                self.set_menu_context(Some(workbench_model::ActionContext::empty(MenuPlace::Tab)))
            }
        }
        // Compare with › what the modules list (the other tabs with files), then their items
        // (the clipboard).
        let mut compare = Vec::new();
        if path.is_some() {
            compare = self.listed_items(MenuPlace::Tab, MenuSection::Compare, path.as_deref());
            let contributed = self.section_items(MenuPlace::Tab, MenuSection::Compare);
            if !contributed.is_empty() {
                compare.push(MenuItem::Separator);
                compare.extend(contributed);
            }
        }
        let state = cmd::TabMenuState {
            count: self.tab_count(),
            has_path: path.is_some(),
            in_project,
            pinned: self.tab_pinned(tab),
            can_reopen: self.can_reopen(),
            locked: self.tab_lock(tab).map(|l| l != super::LockState::Writable),
            renamable: self.tab_renamable(tab),
            provisional: self.tab_provisional(tab),
        };
        let mut entries =
            cmd::tab_context_menu((tab, self.tab_id(tab).get()), state, (file_manager, compare));
        // "Open As ›" (what shows the tab's file another way: a chart), the view's own menu,
        // then the modules' menus for the file (Git ›, Local History ›).
        let opens = cmd::menu_entries(self.section_items(MenuPlace::Tab, MenuSection::OpenAs));
        let mut extra = Vec::new();
        if let (false, Some((label, icon))) = (opens.is_empty(), MenuSection::OpenAs.submenu()) {
            let label = i18n::t(label);
            extra.push(ui_workbench::MenuEntry::Submenu {
                label,
                icon: Some(icon),
                entries: opens,
            });
        }
        // The modules' listed submenus for the file ("Open In ›"), "Compare with ›" shown above.
        if let Some(path) = path.as_deref() {
            let target = workbench_model::Target::new(path.to_path_buf(), false);
            let context = workbench_model::ActionContext::new(MenuPlace::Tab, vec![target]);
            extra.extend(self.listed_submenus(&context, &[MenuSection::Compare]));
        }
        let mut view = self.tab_view_menu(tab);
        // A view about a domain (Git's log): that domain's own actions (Pull, Commit…).
        if let Some(domain) = self.tab_view_domain(tab).filter(|_| !is_file) {
            view.extend(self.domain_menu(domain));
        }
        if !extra.is_empty() && !view.is_empty() {
            extra.push(ui_workbench::MenuEntry::Separator);
        }
        extra.extend(view);
        if in_project && is_file {
            let theirs = self.contributed_menus(MenuPlace::TreeFile);
            if !extra.is_empty() && !theirs.is_empty() {
                extra.push(ui_workbench::MenuEntry::Separator);
            }
            extra.extend(theirs);
        }
        if !extra.is_empty() {
            entries.push(ui_workbench::MenuEntry::Separator);
            entries.extend(extra);
        }
        entries
    }
}
