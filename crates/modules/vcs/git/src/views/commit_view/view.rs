//! The screen as a view: what it reacts to, and how its parts are laid out.

use super::parts::{MessagePart, PlacesLane};
use super::text_selection::CodeText;
use super::*;
use ui_components::control::{LaneLook, RowsAsked, RowsLane};
mod capabilities;
mod paint;

/// The places of its parts in [`CommitView::with_controls`]: the dividers, the panes' and the
/// places' scrollbars come before the message.
const MESSAGE: usize = 8;
const CODE: usize = 9;
const PLACES: usize = 10;
const LISTS: usize = 11;
const PLACE_ROWS: usize = 12;

impl CommitView {
    /// Its parts used as controls, the topmost first, with their state of use: the
    /// dividers (each keeping its share in the project's sizes), the panes' scrollbars with
    /// their offsets, the message, the code's text; then the keyboard's lanes without a
    /// place of their own (the places' filter, the lists: their presses are the screen's,
    /// which gives them the focus). The message has the keys when no other lane does; the
    /// places' rows follow their filter.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let sizes = self.sizes.as_ref();
        let [d0, d1, d2, d3] = &mut self.dividers.0;
        let (b2, s2) = (&mut self.bars[DIFF], &mut self.scrolls[DIFF]);
        let [l0, l1] = &mut self.file_lists.views;
        let (mut g0, mut g1) = (Grip { divider: d0, sizes }, Grip { divider: d1, sizes });
        let (mut g2, mut g3) = (Grip { divider: d2, sizes }, Grip { divider: d3, sizes });
        let mut t0 = ui_components::control::ListBar { list: l0 };
        let mut t1 = ui_components::control::ListBar { list: l1 };
        let mut t2 = Thumb { bar: b2, offset: s2 };
        let draft = self.repo.as_ref().map(|repo| repo.root());
        let mut message = MessagePart { field: &mut self.message, draft };
        let mut code =
            CodeText { code: &mut self.code, diff: self.staging.model().diff.get().as_deref() };
        let mut edited = false;
        let filter = &mut self.places_filter;
        let mut places = PlacesLane { filter, edited: &mut edited, leave: &mut self.leave_places };
        // Flat lists the screen moves across: Tab and every text its own (a space stages).
        let look = LaneLook { keeps_tab: true, flat: true, any_text: true };
        let mut lists = RowsLane { asked: &mut self.lists_asked, look };
        let mut places_bar = ui_components::control::ListBar { list: self.place_tree.list_mut() };
        let mut rows = RowsLane::new(&mut self.place_asked);
        let mut parts: [&mut dyn Control; 13] = [
            &mut g0,
            &mut g1,
            &mut g2,
            &mut g3,
            &mut t0,
            &mut t1,
            &mut t2,
            &mut places_bar,
            &mut message,
            &mut code,
            &mut places,
            &mut lists,
            &mut rows,
        ];
        if self.controls.focused().is_none() {
            self.controls.focus(&mut parts, Some(MESSAGE));
        }
        let answer = f(&mut self.controls, &mut parts);
        if edited {
            self.place_tree.list_mut().scroll_to(0.0);
            self.lay_places();
        }
        answer
    }

    /// Where the keyboard goes: the lane with the focus.
    pub(super) fn keys(&self) -> Keys {
        match self.controls.focused() {
            Some(PLACES) => Keys::Places,
            Some(LISTS) => Keys::Lists,
            Some(PLACE_ROWS) => Keys::PlaceRows,
            _ => Keys::Message,
        }
    }

    /// The keyboard given to `keys`' lane.
    pub(super) fn set_keys(&mut self, keys: Keys) {
        let lane = match keys {
            Keys::Message => MESSAGE,
            Keys::Lists => LISTS,
            Keys::Places => PLACES,
            Keys::PlaceRows => PLACE_ROWS,
        };
        // The places' rows show whether they have the keys (their chosen row's fill).
        if keys == Keys::PlaceRows {
            self.place_tree.list_mut().cursor_mut().take_keys();
        } else {
            self.place_tree.list_mut().focus_lost();
        }
        self.with_controls(|c, parts| c.focus(parts, Some(lane)));
    }

    /// A key the lists were asked (they have the keyboard): ↑ ↓ (pages, ends) through the
    /// files of both (⇧: choosing a run on the shown file's list), ↵ opens the shown one,
    /// Tab to the message.
    fn lists_key(&mut self, key: ViewerKey, reach: ui_components::KeyReach) {
        match key {
            // ⇧: the run chosen grows (or shrinks) along the shown file's list.
            ViewerKey::Up if reach.extend => self.extend(-1),
            ViewerKey::Down if reach.extend => self.extend(1),
            ViewerKey::Up => self.step(-1),
            ViewerKey::Down => self.step(1),
            ViewerKey::PageUp => self.step(-10),
            ViewerKey::PageDown => self.step(10),
            ViewerKey::Home => self.step(isize::MIN / 2),
            ViewerKey::End => self.step(isize::MAX / 2),
            ViewerKey::Enter => self.pending = self.open_shown(),
            ViewerKey::Tab => self.set_keys(Keys::Message),
            _ => {}
        }
    }

    /// Text typed or `pasted`, to the lane with the keys. In the lists, Space moves the
    /// shown file to the other list; anything else goes to the message (the keyboard with
    /// it). `true` if a lane took it.
    fn take_text(&mut self, text: &str, pasted: bool) -> bool {
        let give = |c: &mut Controls, parts: &mut [&mut dyn Control], text: &str| {
            if pasted { c.paste(parts, text) } else { c.text(parts, text) }
        };
        let answered = self.with_controls(|c, parts| give(c, parts, text));
        if answered == Some(PLACE_ROWS) {
            self.place_asked_now();
            return true;
        }
        if answered == Some(LISTS)
            && let Some(RowsAsked::Text(typed)) = self.lists_asked.take()
        {
            if typed == " " {
                self.toggle_shown();
                return true;
            }
            self.set_keys(Keys::Message);
            return self.with_controls(|c, parts| give(c, parts, &typed)).is_some();
        }
        answered.is_some()
    }

    /// Made again at a start: its project's repository found again (none: it's gone).
    fn restore(&mut self, restored: &ui_components::Restored) {
        let repo = restored.project.as_deref().and_then(git::GitRepository::discover);
        match repo {
            Some(repo) => {
                let data = CommitData { repo: Arc::new(repo), project: restored.id, docked: true };
                self.show_commit(&data);
                // The Git window made again from the session: its other fixed tab too.
                self.pending = Some(crate::views::log_view::missing_fixed_tabs());
            }
            None => self.gone = true,
        }
    }

    /// The repository `data` names, its changes listed for a commit.
    fn show_commit(&mut self, data: &CommitData) {
        self.repo = Some(Arc::clone(&data.repo));
        self.staging.send(StagingMessage::Tree(crate::tree()));
        self.staging.send(StagingMessage::Repository(Some(Arc::clone(&data.repo))));
        self.project = data.project;
        self.docked = data.docked;
        // Its sections at once; what's in them comes with the lists.
        self.lay_places();
        self.generation = self.changes_generation().unwrap_or(0);
        // The draft written before (not committed yet).
        let draft = drafts().get(data.repo.root()).cloned();
        if let Some(draft) = draft
            && self.message.text().is_empty()
        {
            self.message.set_text(&draft);
        }
        self.refresh();
    }
}

impl Viewer for CommitView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        ui_components::Given::of(data)
            .on(|sizes: &LayoutSizes| {
                for divider in &mut self.dividers.0 {
                    divider.take_sizes(sizes);
                }
                self.sizes = Some(sizes.clone());
            })
            // Made again at a start (the Git window's Commit tab): its project's repository
            // found again.
            .on(|restored: &ui_components::Restored| self.restore(restored))
            .on(|data: &CommitData| self.show_commit(data));
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.pending.take()
    }

    fn context_menu(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        // A branch's, a tag's or no menu: on no file.
        self.menu_on.clear();
        let hit = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)?;
        let (i, staged) = match hit {
            Hit::Row(i, staged) | Hit::Check(i, staged) => (i, staged),
            // A branch's or a tag's: the same menu as the log's branches panel.
            Hit::Place(i) => {
                if self.stash_at(i).is_some() {
                    return Some(crate::stash_menu::rows(i));
                }
                let on = self.menu_ref(i)?;
                return Some(crate::ref_menu::rows(i, &on, &self.remotes));
            }
            _ => return None,
        };
        if !self.among_marked(i, staged) {
            self.select(i, staged);
        }
        self.menu_on = self.reached(i, staged);
        self.file_menu(i, staged)
    }

    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        let files = self.menu_on.iter().filter_map(|p| self.file_path(p));
        files.map(|path| workbench_model::Target::new(path, false)).collect()
    }

    /// Git's: its own rows already are Git's menu for the files.
    fn menu_domain(&self) -> Option<&'static str> {
        Some(crate::DOMAIN)
    }

    fn poll(&mut self) -> bool {
        let mut changed = false;
        let opened = self.opening.poll();
        if opened.is_some() {
            self.pending = opened;
            changed = true;
        }
        // The files changed (here or outside): the lists read again.
        if !self.staging.model().reading()
            && let Some(generation) = self.changes_generation()
            && generation != self.generation
        {
            self.generation = generation;
            self.refresh();
        }
        changed |= self.take_places();
        let stamps =
            |m: &Staging| (m.files.stamp(), m.committed.stamp(), m.branch.stamp(), m.ended.stamp());
        let before = stamps(self.staging.model());
        if self.staging.drain().changed {
            let model = self.staging.model();
            let now = stamps(model);
            let diff_id = model.diff.get().as_ref().map_or(0, |d| d.id);
            if now.0 != before.0 {
                self.files_read();
            }
            if now.2 != before.2 {
                self.lay_places();
            }
            // Done by the view itself: the project's status read again at once too.
            if now.3 != before.3 {
                self.tell_status();
            }
            // Committed: its draft goes.
            if now.1 != before.1
                && let Some(repo) = &self.repo
            {
                drafts().remove(repo.root());
            }
            // New changes shown: places in the old ones mean nothing in them.
            if diff_id != self.diff_seen {
                self.diff_seen = diff_id;
                self.lines.clear();
                self.line_anchor = None;
                self.code.clear();
            }
            self.take_message();
            changed = true;
        }
        changed
            || (self.staging.model().busy() && !*self.staging.model().asking.get())
            || self.opening.is_busy()
    }

    /// The app's edit commands, for the message.
    fn command(&mut self, id: &str) -> bool {
        // The places' filter with the keyboard: the edit commands are its, and nothing else
        // is taken meanwhile.
        if self.keys() == Keys::Places {
            return self.with_controls(|c, parts| c.command(parts, id)).is_some();
        }
        // The message with the keyboard: its edit commands.
        if self.with_controls(|c, parts| c.command(parts, id)).is_some() {
            return true;
        }
        if self.file_command(id) {
            return true;
        }
        // A row of a stash's menu, of a branch's.
        if let Some(action) = crate::stash_menu::chosen(id, |i| self.stash_at(i)) {
            self.pending = action;
            return true;
        }
        if let Some(action) = crate::ref_menu::chosen(id, |i| self.menu_ref(i), &self.remotes) {
            self.pending = action;
            return true;
        }
        match id {
            "select_all" if self.keys() == Keys::Lists => {
                self.mark_all();
                true
            }
            // ⌘ / Ctrl+↵ (the module's command).
            "commit" => self.commit(),
            // The lists with the keyboard: the message still takes the other edits.
            _ => {
                let draft = self.repo.as_ref().map(|repo| repo.root());
                MessagePart { field: &mut self.message, draft }.command(id)
            }
        }
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        // A divider (two clicks: back where it starts), a pane's scrollbar, the message (two
        // clicks: a word; three: its line), the code's text. A press on none of them keeps
        // the keyboard where it is (the screen's own parts move it: [`Self::click`]).
        let pressed = self.with_controls(|c, parts| {
            let had = c.focused();
            let pressed = c.press(parts, p, clicks);
            if pressed.is_none() {
                c.focus(parts, had);
            }
            pressed
        });
        match pressed {
            // A divider, a scrollbar, the code: the code's selection stays theirs.
            Some((i, _)) if i < MESSAGE || i == CODE => return None,
            // Anywhere else a selection of the code ends.
            Some(_) => {
                self.code.clear();
                return None;
            }
            None => self.code.clear(),
        }
        // A branch or a tag of the places, twice: switched to; a stash: brought back.
        if clicks == 2
            && let Some(Hit::Place(i)) =
                self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
        {
            return self.place_twice(i);
        }
        if clicks == 2
            && let Some(open) = self.open_at(p)
        {
            return Some(open);
        }
        self.click(p)
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        let hit = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)?;
        // A file or a list clicked: the keyboard goes through the lists; the places' filter
        // (a control: its presses are its own) keeps it only until something else is clicked.
        if matches!(hit, Hit::Check(..) | Hit::Row(..) | Hit::All(_)) {
            self.set_keys(Keys::Lists);
        } else if let Hit::Place(i) = hit {
            // The row clicked chosen: the keys move on from it.
            if let Some(key) = self.place_key_of(i) {
                self.place_tree.list_mut().choose(key);
            }
            self.set_keys(Keys::PlaceRows);
        } else if matches!(self.keys(), Keys::Places | Keys::PlaceRows) {
            self.set_keys(Keys::Message);
        }
        match hit {
            Hit::Check(i, staged) => self.toggle(i, staged),
            Hit::Row(i, staged) => self.pick(i, staged),
            Hit::All(staged) => self.toggle_all(staged),
            Hit::StageHunk(i) => self.toggle_hunk(i),
            Hit::Line(h, l) => self.pick_line(h, l),
            Hit::DiscardHunk(i) => return self.discard_hunk(i),
            Hit::Refresh => self.refresh(),
            Hit::Stash => {
                return Some(ViewerAction::WithHost(ui_components::WithHost::once(|host| {
                    crate::views::stash_dialog::open_push(
                        host,
                        crate::views::stash_dialog::StashPreset::default(),
                    );
                })));
            }
            Hit::Amend => self.set_amend(!self.staging.model().amend.get().on),
            Hit::Commit => {
                self.commit();
            }
            Hit::Message => {
                self.message.press(p, 1, false);
            }
            Hit::Place(i) => return self.pick_place(i),
        }
        None
    }

    fn hover(&mut self, p: Point) -> bool {
        self.pointer = p;
        let hover = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
        let changed = hover != self.hover;
        self.hover = hover;
        let places = self.docked && self.place_tree.hover(p);
        self.with_controls(|c, parts| c.hover(parts, Some(p))) | changed | places
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        // Over the places: they scroll.
        if self.docked && self.places_area.contains(self.pointer) {
            return self.place_tree.list_mut().scroll(dy);
        }
        // Over the message: its own lines scroll.
        let pointer = self.pointer;
        if self.with_controls(|c, parts| c.scroll(parts, pointer, (dx, dy))).is_some() {
            return true;
        }
        let Some(pane) = self.panes.iter().position(|r| r.contains(self.pointer)) else {
            return false;
        };
        // The lists scroll themselves.
        if let Some(view) = self.file_lists.views.get_mut(pane) {
            return view.scroll(dy);
        }
        let (before, sideways) = (self.scrolls[pane], self.diff_x);
        self.scrolls[pane] = (before + dy).max(0.0);
        if pane == DIFF {
            self.diff_x = (sideways + dx).clamp(0.0, self.diff_overflow);
        }
        self.scrolls[pane] != before || self.diff_x != sideways
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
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
}
