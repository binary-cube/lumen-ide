//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for LogView {
    fn press_with(
        &mut self,
        p: Point,
        clicks: u32,
        mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        // Its parts: the Date filter's picker (a press outside closes it; another pill: that
        // one opens), the separator between the details' files and the commit (over both),
        // the files' tree (a double click: the change beside; Tree / List kept), a panel's
        // scrollbar (its thumb taken, or the content jumped there), where nothing else is a
        // separator grabbed. An open filter's list keeps them from a press (it closes).
        let hit = self.hit(p);
        let gates = (hit.is_none(), self.bar.popup.is_none());
        let flat = self.tree.flat;
        let pressed = self.with_controls(gates, |c, parts| {
            let had = c.focused();
            let pressed = c.press(parts, p, clicks);
            if pressed.is_none() {
                c.focus(parts, had);
            }
            pressed
        });
        if let Some((part, _)) = pressed {
            return self.part_pressed((part, p), flat);
        }
        // Outside the open list: it closes (and the press does nothing else).
        if self.bar.popup.is_some()
            && !matches!(hit, Some(Hit::Popup | Hit::PopupQuery | Hit::PopupRow(_)))
        {
            let open = self.bar.popup.as_ref().and_then(|p| p.kind);
            self.close_popup();
            // Another pill: its list opens instead.
            if let Some(Hit::Pill(kind)) = hit
                && Some(kind) != open
            {
                self.toggle_popup(kind);
            }
            return None;
        }
        // A field keeps the keys only while it's pressed into.
        if !matches!(hit, Some(Hit::TextField | Hit::PopupQuery | Hit::BranchSearch)) {
            self.bar.focus = None;
        }
        if let Some(hit) = hit
            && self.press_filter(hit, p, clicks)
        {
            self.unfocus_files();
            return None;
        }
        // The files where their tree takes nothing: they keep the keys.
        if hit == Some(Hit::Files) {
            self.focus_files();
            return None;
        }
        self.unfocus_files();
        self.press_hit(hit?, clicks, mods)
    }

    /// A branch's commits to push and to pull, over its arrows; the files' buttons.
    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        if let Some(tip) = self.controls.tooltip_at(p) {
            return Some(tip);
        }
        let (r, i) = self.hits.iter().rev().find_map(|(r, h)| match h {
            Hit::BranchSync(i) if r.contains(p) => Some((*r, *i)),
            _ => None,
        })?;
        let BranchItem::Ref { name, .. } = &self.branch_rows.get(i)?.item else { return None };
        let state = self.branch_states.iter().find(|s| s.branch == *name)?;
        let upstream = state.upstream.as_deref().unwrap_or_default();
        Some(ui_components::Tip::new(
            r,
            tr!(
                "git.branch_sync_tip",
                ahead = state.ahead,
                behind = state.behind,
                upstream = upstream
            ),
        ))
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // The Date picker open (the arrow outside it), the separators (one dragged keeps its
        // cursor wherever the pointer goes: the drag notes it).
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        let hit = self.hit(p);
        // The search fields: the text's cursor, a hand on their ×.
        let field = match hit? {
            Hit::TextField => Some(&self.bar.text),
            Hit::BranchSearch => Some(&self.bar.branch_query),
            Hit::PopupQuery => self.bar.popup.as_ref().map(|popup| &popup.query),
            _ => None,
        };
        Some(field.and_then(|f| Control::cursor(f, p)).unwrap_or(ViewerCursor::Pointer))
    }
}

impl ui_components::Selecting for LogView {
    /// What's selected in the field with the keys (read from `&self`: each its own).
    fn selected_text(&self) -> Option<String> {
        if let Some(picker) = &self.bar.picker {
            return picker.selected_text();
        }
        if self.files_focused() && self.tree.searching {
            return self.tree.selected_text();
        }
        self.field_selection()
    }
}

impl ui_components::Upkeep for LogView {
    /// Hidden a while: everything is let go (the commits, the graph, the references, the
    /// details) and read again when it's shown.
    fn purge(&mut self) {
        self.tell_history(HistoryMessage::Reset(None));
        self.clear_selection_state();
        self.refs = None;
        self.shared = None;
        self.shared_taken = 0;
        self.branch_rows = Vec::new();
        self.message = None;
        // The lists read for the filters go too (read again when opened).
        self.bar.lists = None;
        self.bar.popup = None;
        self.stale = true;
    }
}

impl ui_components::InTab for LogView {
    /// The whole log is a fixed tab of the Git window; a file's history closes.
    fn closable(&self) -> bool {
        self.path.is_some()
    }

    /// Made again at the next start, in its place (a file's history: by its path).
    fn restorable(&self) -> bool {
        true
    }

    /// The whole log: found by its own name whatever language its tab was named in.
    fn panel_key(&self) -> Option<&'static str> {
        self.path.is_none().then_some(LOG_KEY)
    }

    fn memento(&self) -> Option<String> {
        self.path.clone()
    }

    /// Made again where there's no repository any more: it goes.
    fn closed(&self) -> bool {
        self.gone
    }

    fn status(&self) -> Option<String> {
        let count = self.rows().len();
        Some(if self.complete() {
            tr!("git.commits", count = count)
        } else {
            tr!("git.commits_more", count = count)
        })
    }
}

impl LogView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames {
            // The filter's typing pause ending: its search runs then.
            at: self.bar.typed_at.map(|t| t + super::super::filters::TYPING_PAUSE),
            loading: self.loading(),
            ..ui_components::Frames::default()
        }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        // The loader turns while something is read.
        self.reading() || self.details_loading.is_busy() || self.bar.lists_loading.is_busy()
    }
}

impl LogView {
    /// One of its parts took the press (`part`, at `p`): the open list's thumb (its search
    /// keeps the keys), the Date picker's answer, the files' separator (a double click puts
    /// it back), the files' tree (Tree / List kept; a double click: the change beside).
    fn part_pressed(&mut self, (part, p): (usize, Point), flat: bool) -> Option<ViewerAction> {
        match part {
            // The open list's thumb: its search keeps the keys.
            LIST_BAR => None,
            DATE => {
                self.take_date_answer(p);
                None
            }
            SPLIT => {
                if std::mem::take(&mut self.split_reset) {
                    self.reset_files_split();
                }
                None
            }
            TREE => {
                self.bar.focus = None;
                if self.tree.flat != flat
                    && let Some(sizes) = &self.sizes
                {
                    let mode = if self.tree.flat { 1.0 } else { 0.0 };
                    sizes.set(crate::views::files_tree::LIST_MODE, mode);
                }
                self.take_opened()
            }
            _ => {
                self.bar.focus = None;
                self.unfocus_files();
                None
            }
        }
    }

    /// What's under a press does: a branch chosen (a double click switches to it), every
    /// file shown, a row chosen, a command, the log read again, the details closed.
    fn press_hit(
        &mut self,
        hit: Hit,
        clicks: u32,
        mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        match hit {
            // A folder opens / closes; a branch is chosen, its log shown; a double click
            // switches to it.
            Hit::Branch(i) => {
                self.branch_selected = Some(i);
                // The keys move on from it, through the branches.
                self.focus_branches(i);
                if clicks >= 2 {
                    let menu = self.menu_ref(i);
                    let wanted = menu
                        .filter(|on| !on.current)
                        .and_then(|on| crate::switch::Wanted::of(&on.name, on.kind?));
                    return wanted.map(crate::ref_menu::switch_action);
                }
                self.choose_branch(i);
                None
            }
            Hit::BranchSync(_) => None,
            Hit::AllFiles => {
                self.all_files = !self.all_files;
                self.refresh_files();
                None
            }
            Hit::Row(i) => {
                self.select_with(i, mods);
                None
            }
            Hit::Command(id) => Some(ViewerAction::RunCommand(id.to_owned())),
            Hit::Refresh => {
                self.reload();
                None
            }
            Hit::CloseDetails => {
                self.clear_selection_state();
                None
            }
            _ => None,
        }
    }
}
