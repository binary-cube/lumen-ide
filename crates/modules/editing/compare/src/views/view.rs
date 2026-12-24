//! The comparison as a view: what it reacts to (clicks, the separators dragged, keys, scrolling)
//! and saving the composed file.

use crate::views::parts::{BUTTONS, DIVIDERS, FIELD};
use crate::*;
use ui_components::FileView;
use ui_components::Selecting;
mod capabilities;
mod paint;

impl Compare {
    /// Two texts to compare, laid side by side and compared on a worker.
    fn take_compare(&mut self, input: &CompareInput) {
        self.resolving = None;
        self.follow_field();
        let (left, lcrlf, ltrail) = split_lines(&input.left.1);
        let (right, rcrlf, rtrail) = split_lines(&input.right.1);
        self.left_path = input.left.0.clone();
        self.right_path = input.right.0.clone();
        self.labels = input.labels.clone();
        self.read_only = input.read_only;
        self.left = left;
        self.right = right;
        self.crlf = (lcrlf, rcrlf);
        self.trailing_newline = (ltrail, rtrail);
        self.scroll = 0.0;
        self.loaded = false;
        self.diff_in_background();
    }
}

impl Viewer for Compare {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        ui_components::Given::of(data)
            .on(|sizes: &workbench_model::LayoutSizes| self.take_sizes(sizes))
            .on(|input: &MergeInput| self.take_merge(input))
            .on(|input: &CompareInput| self.take_compare(input));
    }

    fn poll(&mut self) -> bool {
        self.take_found()
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    /// The wheel: to the part under the mouse that scrolls (the field written by hand),
    /// else the rows, and across only the column under the mouse.
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        if self.with_controls(|c, parts| c.scroll_hovered(parts, (dx, dy))).is_some() {
            return true;
        }
        let pointer = self.pointer;
        let before = self.scroll;
        self.scroll += dy;
        self.clamp_scroll();
        // Across: only the column under the mouse.
        let across = match self.column_at(pointer) {
            Some(i) => self.across[i].go(self.across[i].offset + dx),
            None => false,
        };
        self.scroll != before || across
    }

    /// The part holding the pointer follows it (a separator moved resizes its columns),
    /// else the selection being made, else the overview's thumb.
    fn drag(&mut self, p: Point) -> bool {
        if let Some((part, changed)) = self.with_controls(|c, parts| c.drag(parts, p)) {
            return changed || DIVIDERS.contains(&part);
        }
        if self.selecting {
            return self.drag_select(p);
        }
        if let Some(grab) = self.overview_grab {
            self.drag_overview(p.y, grab);
            return true;
        }
        false
    }

    fn release(&mut self) -> bool {
        self.resizing = false;
        if let Some((part, changed)) = self.with_controls(|c, parts| c.release(parts)) {
            // A separator let go: the columns' places are kept.
            if DIVIDERS.contains(&part) && changed {
                self.keep_splits();
            }
            return changed;
        }
        if std::mem::take(&mut self.selecting) {
            return true;
        }
        self.overview_grab.take().is_some()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Its parts first: the field written by hand, a column's bar across (its code
        // scrolled there), a button (the buttons on a separator win), a separator (grabbed
        // over a difference's rows too: it's above them).
        let clicks = self.press_clicks.max(1);
        let hit = match self.with_controls(|c, parts| c.press(parts, p, clicks)) {
            Some((BUTTONS, _)) => self.pressed.take(),
            Some((part, _)) => {
                self.resizing = DIVIDERS.contains(&part);
                return None;
            }
            None => self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h),
        };
        let Some(hit) = hit else {
            // On the code: the selection starts (elsewhere, what was selected goes).
            match self.code_at(p) {
                Some(which) => self.begin_select(which, p, self.press_clicks.max(1)),
                None => self.selection = None,
            }
            return None;
        };
        match hit {
            Hit::Mode(merge) => {
                self.merge = merge || self.resolving.is_some();
                self.rebuild_rows();
            }
            Hit::Target(side) => {
                // The unmodified result follows the file being written to.
                let untouched = self.picks.iter().all(|&p| p == self.default_pick());
                self.target = Some(side);
                if untouched {
                    self.picks = vec![self.default_pick(); self.changes()];
                }
                self.rebuild_rows();
            }
            Hit::ByHand => self.toggle_by_hand(),
            Hit::AllLeft => self.pick_all(Pick::Left),
            Hit::AllRight => self.pick_all(Pick::Right),
            Hit::Prev => self.reveal_change(self.current.saturating_sub(1)),
            Hit::Next => {
                self.reveal_change((self.current + 1).min(self.changes().saturating_sub(1)))
            }
            Hit::Pick(change, pick) => {
                // Both / neither can toggle back to the file being written to.
                let current = self.picks.get(change).copied();
                let pick = if current == Some(pick) && matches!(pick, Pick::Both | Pick::None) {
                    self.initial_pick(change)
                } else {
                    pick
                };
                self.set_pick(change, pick);
            }
            // A difference's rows: it becomes the current one, and the selection starts.
            Hit::Select(change) => {
                self.current = change;
                match self.code_at(p) {
                    Some(which) => self.begin_select(which, p, self.press_clicks.max(1)),
                    None => self.selection = None,
                }
            }
            Hit::Save => {
                let _ = self.save();
                return self.pending.take();
            }
            // On the thumb: taken where it was pressed; elsewhere: the thumb centred there,
            // and held by its middle (dragged on without letting go).
            Hit::Overview => {
                let thumb = self.overview_thumb();
                let grab = if thumb.contains(p) {
                    p.y - thumb.min_y()
                } else {
                    let grab = thumb.size.height / 2.0;
                    self.drag_overview(p.y, grab);
                    grab
                };
                self.overview_grab = Some(grab);
            }
        }
        None
    }

    /// Its parts told where the mouse is (a separator lights up only where no button is,
    /// a bar across widens), and the place under it kept.
    fn hover(&mut self, p: Point) -> bool {
        self.pointer = p;
        let parts = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        let before = self.hover;
        self.hover = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
        parts || before != self.hover
    }

    /// Its actions ([`ACTIONS`]); a part with the keys takes the edit commands (and leaves
    /// the comparison's alone).
    fn command(&mut self, id: &str) -> bool {
        let (used, focused) = self.with_controls(|c, parts| (c.command(parts, id), c.focused()));
        if focused.is_some() {
            return used.is_some();
        }
        match id {
            "select_all" => return self.select_all(),
            "next" => self.reveal_change((self.current + 1).min(self.changes().saturating_sub(1))),
            "previous" => self.reveal_change(self.current.saturating_sub(1)),
            "take_left" if self.merge => self.set_pick(self.current, Pick::Left),
            "take_right" if self.merge => self.set_pick(self.current, Pick::Right),
            "merge" if self.writable() && self.resolving.is_none() => {
                self.merge = !self.merge;
                self.rebuild_rows();
            }
            _ => return false,
        }
        true
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.pending.take()
    }

    fn file_view(&self) -> Option<&dyn ui_components::FileView> {
        Some(self)
    }

    fn file_view_mut(&mut self) -> Option<&mut dyn ui_components::FileView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn placed(&self) -> Option<&dyn ui_components::Placed> {
        Some(self)
    }

    fn placed_mut(&mut self) -> Option<&mut dyn ui_components::Placed> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }
}
