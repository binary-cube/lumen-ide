//! The status bar's popovers: an item's window and the "…" menu, hovered, clicked, placed and drawn.

use super::*;

impl Workbench {
    /// The mouse at `p` over the bar: an item with a window opens it (over that item); away
    /// from the item and its window, an unpinned one closes. `true`: a redraw.
    pub(in crate::workbench) fn hover_status_popover(&mut self, p: Point) -> bool {
        // The resources pinned: their pills say it already, no window over the meter (pinned
        // just now, before a frame opened them, too).
        let pills = self.resources.pills.is_open() || self.resources_pinned();
        let over = self
            .status_area
            .bar
            .hit(p)
            .filter(|a| POPOVER_ITEMS.contains(a))
            .filter(|a| !(pills && *a == RESOURCES));
        if let Some(owner) = over
            && let Some(anchor) = self.status_area.bar.action_rect(owner)
        {
            let changed = self.status_area.popover.owner() != Some(owner);
            self.status_area.popover.open(owner, anchor);
            return changed;
        }
        if self.status_area.popover.is_open() && !self.status_area.popover.keeps(p) {
            self.status_area.popover.close();
            return true;
        }
        false
    }

    /// A click on an item with a window: it opens (or closes, when it's open for it and not
    /// pinned).
    pub(in crate::workbench) fn click_status_popover(&mut self, owner: &'static str) {
        if self.status_area.popover.owner() == Some(owner) && !self.status_area.popover.pinned() {
            self.status_area.popover.close();
            return;
        }
        if let Some(anchor) = self.status_area.bar.action_rect(owner) {
            self.status_area.popover.open(owner, anchor);
        }
    }

    /// A row of the `…` list for an item with a window chosen (`action`: the item's): what
    /// its click in the bar does — the resources pinned or unpinned, else its window, over
    /// the `…` (its item isn't shown). `None`: no command to run.
    pub fn status_more_chosen(&mut self, action: &str) -> Option<&'static str> {
        let owner = POPOVER_ITEMS.into_iter().find(|a| *a == action)?;
        if owner == RESOURCES {
            self.toggle_resources_pin();
            return None;
        }
        if let Some(anchor) = self.status_popover_anchor(owner) {
            self.status_area.popover.open(owner, anchor);
        }
        None
    }

    /// Where an item's window stands: over the item, or over the `…` while the item is in
    /// its list.
    pub(super) fn status_popover_anchor(&self, owner: &str) -> Option<kernel::Rect> {
        self.status_area.bar.action_rect(owner).or_else(|| {
            self.status_area
                .bar
                .hidden()
                .iter()
                .any(|i| i.action == Some(owner))
                .then(|| self.status_area.bar.action_rect(ui_workbench::STATUS_MORE))
                .flatten()
        })
    }

    /// A bar item's window opened by its name (`file`), as its click would (snapshots).
    #[cfg(feature = "snapshot")]
    pub fn open_status_popover(&mut self, which: &str) {
        let owner = match which {
            "file" => FILE_DETAILS,
            "resources" | "resources-pinned" => RESOURCES,
            _ => return,
        };
        if which == "resources-pinned" {
            // For this run only (the setting isn't written).
            self.resources.pinned = Some(true);
            return;
        }
        self.click_status_popover(owner);
    }

    pub(super) fn paint_status_popover(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        let Some(owner) = self.status_area.popover.owner() else { return };
        let rows = match owner {
            FILE_DETAILS => self.file_detail_rows(),
            RESOURCES => self.resource_rows(),
            _ => Vec::new(),
        };
        // Its item gone (another tab, a wider window's bar without it): it goes too.
        let Some(anchor) = self.status_popover_anchor(owner).filter(|_| !rows.is_empty()) else {
            self.status_area.popover.close();
            return;
        };
        self.status_area.popover.open(owner, anchor);
        // Over its item, its right edge on the item's, kept within the cards' corner (as far
        // from their right edge as from their bottom): over whatever is there, never moved
        // by the panels' sizes.
        // (The window keeps 8 px inside what it's given.)
        let width = (self.cards_corner().x + (8.0 * self.scale).round()).max(0.0);
        let viewport = Rect::new((0.0, 0.0), (width, self.size.height as f32));
        let bar_top = self.status_area.bar.bounds().min_y();
        self.status_area.popover.paint(
            (scene, text),
            ui_workbench::PopoverLook {
                icons: &self.look.icons,
                palette: &self.palette,
                scale: self.scale,
            },
            ui_workbench::PopoverSpec {
                viewport,
                bar_top,
                rows: &rows,
                title: (owner == RESOURCES).then(|| tr!("status.resources")).as_deref(),
                pinnable: owner == RESOURCES,
            },
        );
    }

    /// The `…`'s list, above it: the items that didn't fit, each a row running what its
    /// click in the bar runs (one that runs nothing only tells: chosen, the list closes).
    pub fn open_status_more(&mut self) {
        let entries = self.status_more_entries();
        let Some(anchor) = self.status_area.bar.action_rect(ui_workbench::STATUS_MORE) else {
            return;
        };
        // Opened at the `…`'s top: it doesn't fit below, so it stands above it.
        self.open_context_menu(entries, kernel::Point::new(anchor.min_x(), anchor.min_y()));
    }

    /// The `…` list's rows: the items that didn't fit.
    pub(super) fn status_more_entries(&self) -> Vec<ui_workbench::MenuEntry> {
        self.status_area
            .bar
            .hidden()
            .iter()
            .map(|item| {
                let label = item
                    .menu_label
                    .clone()
                    .filter(|l| !l.is_empty())
                    .or_else(|| (!item.text.is_empty()).then(|| item.text.clone()))
                    .or_else(|| {
                        item.action.map(|a| crate::commands::label(command_model::CommandId(a)))
                    })
                    .unwrap_or_default();
                let action = item.action.unwrap_or_default();
                // An item with a window: its row opens it (over the `…`); the others run
                // their command.
                let id = if POPOVER_ITEMS.contains(&action) {
                    format!("{STATUS_MENU}{action}")
                } else {
                    action.to_owned()
                };
                ui_workbench::MenuEntry::Item {
                    id,
                    label,
                    shortcut: None,
                    icon: item.menu_icon,
                    on: None,
                    look: ui_workbench::RowLook::default(),
                }
            })
            .collect()
    }
}
