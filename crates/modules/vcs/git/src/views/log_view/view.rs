//! The log as a view: what it reacts to (clicks, keys, scrolling, the panes' separators).

use super::*;
use ui_components::Pointing;

use ui_components::control::{Control, Controls, Divider, ListBar, ScrollThumb, Shown, Thumb};
use ui_components::date_range::{RangeAnswer, RangePart};

use super::parts::{BarField, DatePart, FilesSeam};
use crate::views::parts::{Tune, Tuned};

mod capabilities;
mod painting;
mod typing;

/// The places of its parts in [`LogView::with_controls`]: the Date picker (over everything
/// while open), the files' separator, the files' tree, the panels' scrollbars, the
/// separators between the panels, then the filter bar's field (never hit: it only takes the
/// keys while typed in).
const DATE: usize = 0;
const SPLIT: usize = 1;
const TREE: usize = 2;
const SEPARATORS: std::ops::Range<usize> = 6..8;
const FIELD: usize = 8;
/// The open filter list's scrollbar.
const LIST_BAR: usize = 9;
/// The branches' rows, given the keys when one is clicked.
const BRANCH_ROWS: usize = 10;

impl LogView {
    /// The focus the open Date picker takes (the part that had it kept), or gives back once
    /// it closed: `None` when it stays as it is.
    fn date_refocus(&mut self, open: bool) -> Option<Option<usize>> {
        match self.controls.focused() {
            Some(DATE) if !open => Some(self.before_picker.take()),
            focused if open && focused != Some(DATE) => {
                self.before_picker = focused;
                Some(Some(DATE))
            }
            _ => None,
        }
    }

    /// Whether the chosen commit's files are shown (their tree in the details).
    fn files_shown(&self) -> bool {
        !self.chosen.is_empty() && self.hits.iter().any(|(_, h)| *h == Hit::Files)
    }

    /// Whether the files' search takes the text typed: their tree has the focus (as it will
    /// be once the Date picker moved it: `refocus`) and searches.
    fn files_searching(&self, refocus: Option<Option<usize>>) -> bool {
        refocus.unwrap_or(self.controls.focused()) == Some(TREE) && self.tree.searching
    }

    /// The panels following where the separators were dragged to (the side ones' `at`, the
    /// files' `split_at`).
    fn follow_drags(&mut self, at: [Option<f32>; 2], split_at: Option<f32>) {
        for (i, x) in at.into_iter().enumerate() {
            if let Some(x) = x {
                self.drag_separator(i, x);
            }
        }
        if let Some(y) = split_at {
            self.drag_files_split(y);
        }
    }

    /// Its parts used as controls, the topmost first, with their state of use (see the
    /// places above). The separators between the panels take the pointer only where nothing
    /// of the view is (`free`); the files' separator, the tree and the scrollbars only while
    /// no filter's list is open over them (`listless`: a press then only closes it). Where a
    /// separator was dragged to, the panels follow. The open Date picker has the focus (the
    /// part that had it gets it back when it closes). The bar's field typed in takes the keys
    /// over the focus, the text typed going on to the files' search while it has it. The
    /// bar's presses and its lists keep their own way.
    fn with_controls<R>(
        &mut self,
        (free, listless): (bool, bool),
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut at = [None; 2];
        let mut split_at = None;
        let open = self.bar.picker.is_some();
        // The focus once the Date picker has taken it or given it back (below).
        let refocus = self.date_refocus(open);
        let tree_shown = listless && self.files_shown();
        let text_elsewhere = tree_shown && self.files_searching(refocus);
        let answer = {
            // The Date picker closed, the files' separator not made yet: their places take
            // nothing.
            let mut date = self.bar.picker.as_mut().map(|picker| DatePart {
                part: RangePart { picker, answer: &mut self.date_answer },
            });
            let mut seam = self.files_split.as_mut().map(|splitter| FilesSeam {
                splitter,
                at: &mut split_at,
                reset: &mut self.split_reset,
            });
            let split_shown = listless && !self.chosen.is_empty();
            let mut split = Shown { part: &mut seam, shown: split_shown };
            let mut tree = ui_components::changed_files::TreePart {
                tree: &mut self.tree,
                event: &mut self.opened,
            };
            let tune = Tune { keeps_tab: true, ..Tune::default() };
            let mut tree = Tuned { part: &mut tree, tune };
            let mut tree = Shown { part: &mut tree, shown: tree_shown };
            let mut details =
                ScrollThumb { bar: &mut self.detail_bar, scroll: &mut self.detail_scroll };
            let mut details = Shown { part: &mut details, shown: listless };
            let mut commits = Thumb { bar: &mut self.list_bar, offset: &mut self.scroll };
            let mut commits = Shown { part: &mut commits, shown: listless };
            let mut branches = ListBar { list: self.branch_tree.list_mut() };
            let mut branches = Shown { part: &mut branches, shown: listless };
            let [first, second] = &mut self.splitters;
            let [at_first, at_second] = &mut at;
            let mut left = Divider { splitter: first, at: at_first };
            let mut left = Shown { part: &mut left, shown: free && listless };
            let mut right = Divider { splitter: second, at: at_second };
            let mut right = Shown { part: &mut right, shown: free && listless };
            // The open list's search (the field's) and its scrollbar (a part of its own).
            let (query, list_bar) = match self.bar.popup.as_mut() {
                Some(super::filters::Popup { query, bar, scroll, .. }) => {
                    (Some(query), Some(Thumb { bar, offset: scroll }))
                }
                None => (None, None),
            };
            let mut list_bar = list_bar;
            let mut field = BarField {
                focus: &mut self.bar.focus,
                text: &mut self.bar.text,
                branches: &mut self.bar.branch_query,
                query,
                picker_open: open,
                text_elsewhere,
                answer: &mut self.field_answer,
            };
            let mut rows = ui_components::control::RowsLane::new(&mut self.branch_asked);
            let mut parts: [&mut dyn Control; 11] = [
                &mut date,
                &mut split,
                &mut tree,
                &mut details,
                &mut commits,
                &mut branches,
                &mut left,
                &mut right,
                &mut field,
                &mut list_bar,
                &mut rows,
            ];
            if let Some(to) = refocus {
                self.controls.focus(&mut parts, to);
            }
            f(&mut self.controls, &mut parts)
        };
        self.follow_drags(at, split_at);
        answer
    }

    /// The details' files have the keys.
    pub(super) fn files_focused(&self) -> bool {
        self.controls.focused() == Some(TREE)
    }

    /// The keys given to the details' files (a file's menu asked for).
    pub(super) fn focus_files(&mut self) {
        self.with_controls((true, true), |c, parts| c.focus(parts, Some(TREE)));
    }

    /// The keys taken from the details' files (a press elsewhere).
    fn unfocus_files(&mut self) {
        let focused = self.controls.focused();
        if focused == Some(BRANCH_ROWS) {
            self.branch_tree.list_mut().focus_lost();
        }
        if self.files_focused() || focused == Some(BRANCH_ROWS) {
            self.with_controls((true, true), |c, parts| c.focus(parts, None));
        }
    }

    /// The branches' rows have the keys.
    pub(super) fn branches_focused(&self) -> bool {
        self.controls.focused() == Some(BRANCH_ROWS)
    }

    /// The keys given to the branches' rows, from row `i` (one clicked).
    pub(super) fn focus_branches(&mut self, i: usize) {
        use ui_components::list_view::ListSource;
        let source = branch_rows::BranchNodes {
            rows: &self.branch_rows,
            texts: &self.branch_texts,
            shown: &self.filter.references,
            current: None,
            look: None,
            generation: self.branch_generation,
        };
        if i < source.len() {
            let key = source.key(i);
            self.branch_tree.list_mut().choose(key);
        }
        self.branch_tree.list_mut().cursor_mut().take_keys();
        self.with_controls((true, true), |c, parts| c.focus(parts, Some(BRANCH_ROWS)));
    }

    /// What the Date picker answered: a press outside it closes it (on another pill, that
    /// one's list opens).
    fn take_date_answer(&mut self, p: Point) {
        match self.date_answer.take() {
            Some(RangeAnswer::Chose(event)) => self.picker_event(event),
            Some(RangeAnswer::Outside) => {
                self.close_popup();
                if let Some(Hit::Pill(kind)) = self.hit(p)
                    && kind != filters::FilterKind::Date
                {
                    self.toggle_popup(kind);
                }
            }
            None => {}
        }
    }

    /// What the files' tree opened: the change beside.
    fn take_opened(&mut self) -> Option<ViewerAction> {
        match self.opened.take()? {
            crate::views::files_tree::TreeEvent::Open(i) => self.compare_file(i),
        }
    }

    /// Text typed or `pasted`: to the bar's field typed in (unless the files' search has
    /// it), else to the part with the focus; the Date picker open takes all of it. `true` if
    /// one took it.
    fn take_text(&mut self, text: &str, pasted: bool) -> bool {
        let took = self.with_controls((true, true), |c, parts| {
            if !pasted {
                return c.text(parts, text);
            }
            // A paste the field leaves (the files' search has the text) goes on to the part
            // with the focus, as typed text does.
            c.paste(parts, text).or_else(|| c.text(parts, text))
        });
        self.take_field_answer();
        if took == Some(BRANCH_ROWS) {
            self.branch_asked_now();
        }
        took.is_some()
    }

    /// A key for the part taking the keys (the Date picker, the bar's field typed in, the
    /// files' tree): `true` if it took it.
    fn part_key(&mut self, key: ViewerKey, reach: ui_components::KeyReach) -> bool {
        // Nothing has the focus nor takes the keys (the open picker gets the focus as its
        // parts are made): Tab doesn't give it to a part either.
        if self.controls.focused().is_none()
            && self.bar.picker.is_none()
            && self.bar.focus.is_none()
        {
            return false;
        }
        let Some(part) = self.with_controls((true, true), |c, parts| c.key(parts, key, reach))
        else {
            return false;
        };
        match part {
            DATE => {
                if let Some(RangeAnswer::Chose(event)) = self.date_answer.take() {
                    self.picker_event(event);
                }
            }
            FIELD => self.take_field_answer(),
            BRANCH_ROWS => self.branch_asked_now(),
            _ => {
                if self.opened.is_some() {
                    self.pending = self.take_opened();
                }
            }
        }
        true
    }

    /// Made again at a start: its project's repository found again (none: it's gone).
    fn restore(&mut self, restored: &ui_components::Restored) {
        let repo = restored.project.as_deref().and_then(git::GitRepository::discover);
        let Some(repo) = repo else {
            self.gone = true;
            return;
        };
        self.repo = Some(Arc::new(repo));
        self.queries.clone_from(&restored.queries);
        self.path.clone_from(&restored.memento);
        self.stale = true;
        // The Git window made again from the session: its other fixed tab too.
        self.pending = Some(super::missing_fixed_tabs());
    }

    /// The history `data` asks for shown (read again unless it's what it was just made with).
    fn show_log(&mut self, data: &LogData) {
        // Told again what it was just made with (the Git window opening on it): its first
        // page is already being read.
        let same = self.repo.as_ref().is_some_and(|r| r.root() == data.repo.root())
            && self.path == data.path
            && data.commit.is_none()
            && data.reference.is_none()
            && data.paths.is_empty();
        if same && self.rows().is_empty() && self.reading() {
            return;
        }
        let same_repo = self.repo.as_ref().is_some_and(|r| r.root() == data.repo.root());
        self.repo = Some(Arc::clone(&data.repo));
        self.queries.clone_from(&data.queries);
        self.path.clone_from(&data.path);
        self.wanted.clone_from(&data.commit);
        self.filter = LogFilter::default();
        if let Some(reference) = &data.reference {
            self.filter.references = vec![reference.clone()];
        }
        self.filter.paths.clone_from(&data.paths);
        self.bar = filters::FilterBar::default();
        self.branch_selected = None;
        if same_repo {
            // The same repository (another branch's log, a file's): its references kept, so
            // the branches stay in place while the history is read again.
            self.rebuild_branches();
        } else {
            // Another repository: its own shared references (taken at the next paint).
            self.refs = None;
            self.branch_states.clear();
            self.remotes.clear();
            self.shared = None;
            self.shared_taken = 0;
            self.branch_rows.clear();
        }
        self.reload();
    }
}

impl Viewer for LogView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        ui_components::Given::of(data)
            .on(|sizes: &workbench_model::LayoutSizes| self.take_sizes(sizes))
            // Made again at a start (its project's repository found again; a file's history
            // by its path): read when first shown.
            .on(|restored: &ui_components::Restored| self.restore(restored))
            .on(|data: &LogData| self.show_log(data));
    }

    fn poll(&mut self) -> bool {
        let mut busy = self.take_refs()
            | self.poll_filters()
            | self.bar.lists_loading.is_busy()
            | self.bar.paths_matching.is_busy();
        if let Some(action) = self.opening.poll() {
            self.pending = Some(action);
            busy = true;
        }
        busy |= self.opening.is_busy();
        if self.history.drain().changed {
            self.find_wanted();
            busy = true;
        }
        // Looking further for the commit asked for.
        busy |= self.reading();
        match self.details_loading.finished() {
            Some(Some(chosen)) => self.take_chosen(chosen),
            Some(None) => {}
            None => busy |= self.details_loading.is_busy(),
        }
        busy
    }

    /// Its action: `reload` (the module's command); the rows of its menus.
    fn command(&mut self, id: &str) -> bool {
        if id == "reload" {
            self.reload();
            return true;
        }
        // The app's edit commands, for the part taking the keys (the picker's fields, the
        // bar's field typed in, the files' search).
        if self.bar.picker.is_some() {
            return self.with_controls((true, true), |c, parts| c.command(parts, id)).is_some();
        }
        let took = self.with_controls((true, true), |c, parts| c.command(parts, id));
        self.take_field_answer();
        if took.is_some() {
            return true;
        }
        // A filter's list opened (`filter:branch`…), the text filter set (`filter-text:…`).
        if let Some(text) = id.strip_prefix("filter-text:") {
            self.bar.text.set_text(text);
            self.apply_text();
            return true;
        }
        if let Some(name) = id.strip_prefix("filter:") {
            let kind = filters::FilterKind::ALL.into_iter().find(|k| k.name() == name);
            if let Some(kind) = kind {
                self.toggle_popup(kind);
            }
            return kind.is_some();
        }
        self.menu_command(id)
    }

    /// A right click: a commit's menu, or a file's (of the details).
    fn context_menu(&mut self, p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        self.menu_at(p)
    }

    fn menu_targets(&self) -> Vec<workbench_model::Target> {
        self.menu_on()
    }

    /// Git's: its own rows already are Git's menu for what it shows.
    fn menu_domain(&self) -> Option<&'static str> {
        Some(crate::DOMAIN)
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.pending.take()
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        // Over the open list: it scrolls.
        if let Some(popup) = self.bar.popup.as_mut().filter(|p| p.rect.contains(self.pointer)) {
            let before = popup.scroll;
            popup.scroll = (popup.scroll + dy).max(0.0);
            return popup.scroll != before;
        }
        // Over the files: they scroll (at their end, nothing under them does).
        let pointer = self.pointer;
        let (scrolled, over_files) = self.with_controls((true, true), |c, parts| {
            let over_files = parts[TREE].hit(pointer);
            (c.scroll(parts, pointer, (dx, dy)), over_files)
        });
        if scrolled.is_some() || over_files {
            return scrolled.is_some();
        }
        // Over the details: they scroll (never past their end).
        if self.details_panel.contains(self.pointer) {
            return self.detail_scroll.scroll_by(dy);
        }
        // Over the branches: they scroll.
        if self.branches.contains(self.pointer) {
            return self.branch_tree.list_mut().scroll(dy);
        }
        let before = self.scroll;
        self.scroll += dy;
        self.clamp_scroll();
        self.scroll != before
    }

    fn drag(&mut self, p: Point) -> bool {
        if self.drag_field(p) {
            return true;
        }
        // A separator held follows the pointer even where it can't go further.
        let dragged = self.with_controls((true, true), |c, parts| c.drag(parts, p));
        dragged.is_some_and(|(i, moved)| moved || SEPARATORS.contains(&i))
    }

    fn release(&mut self) -> bool {
        self.field_drag = false;
        let Some((i, released)) = self.with_controls((true, true), |c, parts| c.release(parts))
        else {
            return false;
        };
        // A separator let go: the widths and the files' share are kept.
        if released && (SEPARATORS.contains(&i) || i == SPLIT) {
            self.keep_widths();
        }
        released
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press(p, 1)
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        self.press_with(p, clicks, ui_components::PressMods::default())
    }

    fn hover(&mut self, p: Point) -> bool {
        self.pointer = p;
        let hover = self.hit(p);
        // A separator lights up only where nothing else is.
        let parts = self.with_controls((hover.is_none(), true), |c, parts| c.hover(parts, Some(p)));
        // The Date picker open has the mouse over everything.
        if self.controls.hovered() == Some(DATE) {
            return parts;
        }
        let fields = self.hover_search_fields(p);
        // The branches' rows lit under the mouse.
        let rows = match self.branches.contains(p) {
            true => self.branch_tree.hover(p),
            false => self.branch_tree.hover_out(),
        };
        let changed = (hover != self.hover) | parts | fields | rows;
        self.hover = hover;
        changed
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "git-log");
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
