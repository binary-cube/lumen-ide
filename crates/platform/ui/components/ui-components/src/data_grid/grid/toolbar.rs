//! The grid's own bar: its tools (shown or folded under "…"), their menus (the page sizes, more), what a tool does and when it may.

use super::*;

impl<S: GridSource> DataGrid<S> {
    /// The tools that didn't fit the toolbar's last width (in its "…" menu).
    pub fn collapsed_tools(&self) -> &[Tool] {
        &self.collapsed
    }

    /// Where tool `tool`'s button was last drawn (none: not shown).
    pub fn tool_area(&self, tool: Tool) -> Option<Rect> {
        let hit = tool_hit(tool)?;
        let found = self.hits.iter().find(|(_, h)| *h == hit).map(|(r, _)| *r);
        found.or_else(|| {
            self.marks.iter().find(|(_, m)| *m == Mark::Disabled(tool)).map(|(r, _)| *r)
        })
    }

    /// Whether a menu of its toolbar is asked for and not taken yet.
    pub fn menu_asked(&self) -> bool {
        self.asked_menu.is_some()
    }

    /// The menu its toolbar asked for under one of its buttons, for the view hosting it to
    /// give the app (its own [`crate::Viewer::take_menu`]): taken once.
    pub fn take_menu(&mut self) -> Option<crate::control::AskedMenu> {
        self.asked_menu.take()
    }

    /// Where the button behind `hit` was last drawn.
    pub(super) fn hit_area(&self, hit: Hit) -> Option<Rect> {
        self.hits.iter().find(|(_, h)| *h == hit).map(|(r, _)| *r)
    }

    /// Asks for the "…" menu under its button (`false`: everything fits, there's none).
    pub fn open_more(&mut self) -> bool {
        self.extract_open = false;
        if self.collapsed.is_empty() {
            return false;
        }
        let Some(anchor) = self.hit_area(Hit::More) else { return false };
        self.asked_menu = Some((anchor, self.more_menu()));
        true
    }

    /// Asks for the page sizes' menu under their field (or the "…" holding it).
    pub(in crate::data_grid) fn open_sizes(&mut self) -> bool {
        self.extract_open = false;
        let Some(anchor) = self.hit_area(Hit::PageSize).or_else(|| self.hit_area(Hit::More)) else {
            return false;
        };
        self.asked_menu = Some((anchor, self.sizes_menu()));
        true
    }

    /// The "…" menu: the tools put away, in the toolbar's order and groups, each with its
    /// icon, its name and its keys (those that can't be used now greyed out).
    pub(super) fn more_menu(&self) -> Vec<ViewMenuEntry> {
        let group = |t: Tool| match t {
            Tool::First | Tool::Back | Tool::Forward | Tool::Last | Tool::PageSize => 0,
            Tool::Add | Tool::Delete => 1,
            _ => 2,
        };
        let mut entries = Vec::with_capacity(self.collapsed.len() + 2);
        let mut last = None;
        for &tool in &self.collapsed {
            let Some(id) = tool.id() else { continue };
            if last.is_some_and(|g| g != group(tool)) {
                entries.push(ViewMenuEntry::Separator);
            }
            last = Some(group(tool));
            entries.push(ViewMenuEntry::Item {
                id: format!("{MENU_PREFIX}tool:{id}"),
                label: super::super::paint::tool_label(self, tool),
                shortcut: self.tool_keys(tool),
                icon: super::super::paint::tool_icon(tool),
                look: crate::viewer::RowLook {
                    disabled: !self.tool_enabled(tool),
                    ..Default::default()
                },
            });
        }
        entries
    }

    /// The page sizes' menu: each size and "all" (the one in force checked); with a large
    /// total, a note that showing every row is slow.
    pub(super) fn sizes_menu(&self) -> Vec<ViewMenuEntry> {
        let mut entries: Vec<ViewMenuEntry> = super::super::paging::PAGE_SIZES
            .iter()
            .map(|&n| {
                ViewMenuEntry::item(
                    format!("{MENU_PREFIX}page-size:{n}"),
                    i18n::tr!("grid.page_size", count = n),
                )
                .checked_if(self.paging.size == Some(n))
            })
            .collect();
        entries.push(
            ViewMenuEntry::item(format!("{MENU_PREFIX}page-size:all"), i18n::t("grid.page_all"))
                .checked_if(self.paging.size.is_none()),
        );
        let total = self.source.total().approximate();
        if let Some(total) = total.filter(|t| *t > super::super::paging::LARGE) {
            let warning =
                i18n::tr!("grid.page_all_warning", total = super::super::paint::grouped(total));
            entries.push(ViewMenuEntry::Separator);
            entries.push(
                ViewMenuEntry::item(format!("{MENU_PREFIX}page-size-note"), warning)
                    .disabled_if(true),
            );
        }
        entries
    }

    /// Tool `tool` run as from its button (the "…" menu's rows). `true` if it could be.
    pub fn run_tool(&mut self, tool: Tool) -> bool {
        let Some(hit) = tool_hit(tool) else { return false };
        if !self.tool_enabled(tool) {
            return false;
        }
        self.press_hit(hit, Point::default())
    }

    /// Whether `tool` can be used now (the pages' arrows at the ends can't).
    pub(in crate::data_grid) fn tool_enabled(&self, tool: Tool) -> bool {
        let known = self.source.total().known();
        let rows = self.page_rows();
        let full = self.end.is_none_or(|e| e >= self.paging.start + rows) && rows > 0;
        match tool {
            Tool::First | Tool::Back => self.paging.can_back(),
            Tool::Forward => self.paging.can_forward(known, full),
            Tool::Last => self.paging.can_forward(known, full) && known.is_some(),
            Tool::Add | Tool::Delete => self.can_edit(),
            Tool::Revert | Tool::Submit => self.source.pending() > 0,
            Tool::PageSize => true,
            Tool::Cancel => self.is_loading(),
            _ => true,
        }
    }

    /// Tool `tool`'s keys as the user has them now (none: no command, or no keys).
    pub(in crate::data_grid) fn tool_keys(&self, tool: Tool) -> Option<String> {
        let id = self.commands.and_then(|c| c(tool))?;
        crate::shortcuts::label(id)
    }

    /// Another page size (`None`: every row), the first row shown kept in view.
    pub fn set_page_size(&mut self, size: Option<u32>) {
        if self.paging.size == size {
            return;
        }
        self.paging.resize(size);
        self.scroll_y = 0.0;
        self.end = None;
        self.changed_rows();
    }

    /// The page size chosen in the grid (its popover): kept with the table's layout.
    pub fn choose_page_size(&mut self, size: Option<u32>) {
        self.page_chosen = true;
        self.set_page_size(size);
        self.layout_touched();
    }
}
