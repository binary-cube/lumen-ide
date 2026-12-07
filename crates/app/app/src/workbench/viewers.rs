//! Virtual tabs (the canvas, compare, the theme studio) and viewer actions.

mod actions;
mod pages;
use super::*;

impl Workbench {
    /// Opens `path` at a line and column as written (1-based; a `file:line:column` link),
    /// when given; the editor takes the keyboard.
    pub(super) fn open_file_at(
        &mut self,
        text: &mut TextSystem,
        (path, line): (&Path, Option<u32>),
        column: Option<u32>,
    ) -> MouseResult {
        // As written (1-based): the place asked, 0-based.
        let mut asked = workbench_model::FileOpening::of(path);
        if let Some(line) = line {
            asked = asked.at(line.saturating_sub(1), column.map(|c| c.saturating_sub(1)));
        }
        self.open_asked(text, asked)
    }

    /// A file opened as asked (browsed or kept), at its place: read on a worker either way,
    /// the place (if any) gone to once it's here.
    pub(super) fn open_asked(
        &mut self,
        text: &mut TextSystem,
        asked: workbench_model::FileOpening,
    ) -> MouseResult {
        use crate::workbench::files::browsing::Ready;
        use crate::workbench::files::place::Place;
        let Ready::Open { browsed } = self.ready_for(&asked) else {
            return MouseResult::Redraw;
        };
        let path = asked.path.as_path();
        let keys = self.focus;
        let mut open = |wb: &mut Self| match asked.place {
            None => match wb.show_file(path) {
                Ok(()) => wb.move_focus(Focus::Editor),
                Err(e) => tracing::warn!(path = %path.display(), error = %e, "can't open"),
            },
            Some((line, column)) => {
                let place = match column {
                    Some(column) => Place::Position(line as usize, column as usize),
                    None => Place::Line(line as usize),
                };
                wb.open_at(text, (path, place));
            }
        };
        let Some(browsed) = browsed else {
            open(self);
            return MouseResult::Redraw;
        };
        self.as_browsed(&browsed, open);
        // Its read is the browsed one, those before it overtaken (also when its tab was open
        // already); the keys stay where the browsing goes on (a list walked).
        self.browse_reads(&browsed);
        self.move_focus(keys);
        MouseResult::Redraw
    }

    /// Opens the virtual tab `path` (the canvas, a comparison, the theme studio): brings it
    /// to front if it's already open, otherwise asks the module that shows it. `false` if
    /// no module does (or it failed).
    pub(super) fn open_virtual(&mut self, path: PathBuf) -> bool {
        if let Some(i) = self.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())) {
            self.activate(i);
            return true;
        }
        let provider = self
            .support
            .viewers
            .iter()
            .find(|p| p.kind(&path) == Some(ui_workbench::ViewerKind::Replace));
        let Some(provider) = provider else { return false };
        let mut viewer = match provider.open(&path) {
            Ok(viewer) => viewer,
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "the virtual tab didn't open");
                return false;
            }
        };
        self.give_sizes(viewer.as_mut());
        let mut doc = Document::new("");
        doc.mark_saved(path);
        let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (self.code_font.clone(), None));
        tab.seen_on_disk(&*self.ports.disk);
        tab.viewer = Some(TabViewer::new(
            viewer,
            (provider.id(), ui_workbench::ViewerKind::Replace),
            ViewMode::Preview,
        ));
        self.push_tab(tab);
        true
    }

    /// How text is shown, told to every view and panel holding one (a tab's, the bottom
    /// windows', a side's, a modal's) at its first frame and each time it changes: one
    /// number compared per view, nothing else per frame.
    pub(super) fn sync_text_options(&mut self) {
        let generation = crate::text_options::generation();
        let mut options = None;
        let mut tell = |told: &mut u64| {
            (*told != generation).then(|| {
                *told = generation;
                *options.get_or_insert_with(crate::text_options::current)
            })
        };
        for tab in all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
            // Its code editor, then the view it shows (a preview, a module's).
            if let Some(o) = tell(&mut tab.text_told) {
                tab.view.set_text_options(&o);
            }
            if let Some(v) = &mut tab.viewer
                && let Some(o) = tell(&mut v.text_told)
            {
                v.viewer.set_text_options(&o);
            }
        }
        for window in &mut self.tools.windows {
            for view in window.groups.iter_mut().flat_map(|g| g.views.iter_mut()) {
                if let Some(o) = tell(&mut view.text_told) {
                    view.viewer.set_text_options(&o);
                }
            }
        }
        for side in &mut self.tools.sides {
            if let Some(o) = tell(&mut side.text_told) {
                side.panel.set_text_options(&o);
            }
        }
        if let Some(modal) = &mut self.modal_view
            && let Some(o) = tell(&mut modal.text_told)
        {
            modal.viewer.set_text_options(&o);
        }
    }

    /// Each tab's view told whether it's visible, only when that changed: the active tab of
    /// each group, its view shown (not its editor alone), the window not hidden. Worked out
    /// here, from the groups as they are, before each frame and when the window is hidden
    /// or shown again — whatever moved the tabs (activated, dragged, split, merged, closed).
    /// The window's focus told the same way, to every tab's view, when it changes.
    pub(super) fn sync_shown(&mut self) {
        fn tell(tabs: &mut [Tab], active: usize, (visible, focused): (bool, bool)) {
            for (i, tab) in tabs.iter_mut().enumerate() {
                if let Some(v) = &mut tab.viewer {
                    // The tab chosen (whatever covers the window): told apart from seen.
                    if v.active != Some(i == active) {
                        v.active = Some(i == active);
                        v.viewer.set_active(i == active);
                    }
                    let shown = visible && i == active && v.viewer_visible();
                    if v.shown != shown {
                        v.shown = shown;
                        v.viewer.set_shown(shown);
                    }
                    if v.window_focused != Some(focused) {
                        v.window_focused = Some(focused);
                        v.viewer.set_window_focused(focused);
                    }
                }
            }
        }
        // Under a view drawing the whole window, none is seen.
        let window = (!self.occluded && !self.modal_view_covers(), self.window_focused());
        tell(&mut self.tabs, self.active, window);
        let current = self.editors.current;
        for (g, group) in self.editors.groups.iter_mut().enumerate() {
            // The current group's slot holds nothing: its tabs are the fields'.
            if g != current {
                tell(&mut group.tabs, group.active, window);
            }
        }
        // The bottom window's views too: the active one of each group of the window shown
        // (told chosen whatever covers the window, seen only when nothing does). Found by
        // its place: nothing copied per frame.
        let bottom = self.tools.bottom.as_deref();
        let here = bottom.and_then(|id| self.tools.windows.iter().position(|w| w.id == id));
        for (w, tool) in self.tools.windows.iter_mut().enumerate() {
            let chosen_window = here == Some(w);
            for group in &mut tool.groups {
                let current = group.active;
                for (i, view) in group.views.iter_mut().enumerate() {
                    let chosen = chosen_window && i == current;
                    if view.active != chosen {
                        view.active = chosen;
                        view.viewer.set_active(chosen);
                    }
                    let shown = chosen && window.0;
                    if view.shown != shown {
                        view.shown = shown;
                        view.viewer.set_shown(shown);
                    }
                }
            }
        }
    }

    /// The window hidden (occluded, minimized) or shown again: its views told at once (no
    /// frame is drawn while it's hidden).
    pub fn set_occluded(&mut self, occluded: bool) {
        if self.occluded != occluded {
            self.occluded = occluded;
            self.sync_shown();
        }
    }

    /// The tab of a module's view with `extension` brought to the front, in whichever group
    /// it is (that group made current). `false`: none is open.
    pub(super) fn focus_view_tab(&mut self, extension: &str) -> bool {
        let of = |t: &Tab| is_view_of(t, extension);
        if let Some(i) = self.tabs.iter().position(of) {
            self.activate(i);
            self.move_focus(Focus::Editor);
            return true;
        }
        let current = self.editors.current;
        let found = self.editors.groups.iter().enumerate().find_map(|(g, group)| {
            (g != current).then(|| group.tabs.iter().position(of).map(|i| (g, i))).flatten()
        });
        let Some((g, i)) = found else { return false };
        self.focus_group(g);
        self.activate(i);
        self.move_focus(Focus::Editor);
        true
    }

    /// The group a module's view `path` opens in, when not the current one: the group it's
    /// already open in, else — the current group having none of its kind — a group that has
    /// (another file's local history joins the first one's tabs instead of a new split
    /// growing under the editor for each).
    pub(super) fn group_for_view(&self, path: &Path) -> Option<usize> {
        let current = self.editors.current;
        let others = || (0..self.editors.groups.len()).filter(move |&g| g != current);
        let groups = &self.editors.groups;
        let open_in = |g: usize| groups[g].tabs.iter().any(|t| t.doc.path() == Some(path));
        if self.tabs.iter().any(|t| t.doc.path() == Some(path)) {
            return None;
        }
        if let Some(g) = others().find(|&g| open_in(g)) {
            return Some(g);
        }
        let extension = path.extension()?.to_str()?;
        if self.tabs.iter().any(|t| is_view_of(t, extension)) {
            return None;
        }
        others().find(|&g| groups[g].tabs.iter().any(|t| is_view_of(t, extension)))
    }

    /// A view just made gets the project's dragged sizes (it reads its own, and keeps it
    /// there when the user drags it again) and the load's contributions it may list.
    pub(super) fn give_sizes(&self, viewer: &mut dyn ui_workbench::Viewer) {
        viewer.set_data(&self.data.sizes);
        viewer.set_data(&workbench_model::LoadedData(Arc::clone(&self.support.loaded)));
    }

    #[cfg(feature = "snapshot")]
    /// Starts indexing the project files (diagnostics / snapshots).
    pub fn start_file_index(&mut self) {
        self.ensure_index();
    }

    #[cfg(feature = "snapshot")]
    /// The active viewer still waits for background work (diagnostics / snapshots, a graph).
    pub fn viewer_busy(&mut self) -> bool {
        let tab = self
            .tabs
            .get_mut(self.active)
            .and_then(|t| t.viewer.as_mut())
            .is_some_and(|v| v.viewer.poll());
        // The bottom window's view too (the Git log).
        tab | self.poll_tool_windows() | self.poll_modal_view()
    }

    #[cfg(feature = "snapshot")]
    /// The active tab's view still works in the background (snapshots wait for it).
    pub fn viewer_working(&self) -> bool {
        self.tabs
            .get(self.active)
            .and_then(|t| t.viewer.as_ref())
            .is_some_and(|v| v.viewer.working())
    }

    /// Viewers with new content after a wake (e.g. a decoded image). `true`: redraw.
    pub fn poll_viewers(&mut self) -> bool {
        // A profile recording's outermost step: each view's poll nests under it.
        let _polls = kernel::probe::time("app", "poll");
        // Each named: a profile recording counts whose poll asked for a frame.
        use kernel::probe::{Cause, asked};
        let mut changed = asked("settings", Cause::Poll, self.poll_settings_blocks())
            | asked("tool-windows", Cause::Poll, self.poll_tool_windows())
            | asked("modal-view", Cause::Poll, self.poll_modal_view())
            | asked("fetching", Cause::Poll, self.poll_fetching())
            | asked("opening", Cause::Poll, self.poll_opening())
            | asked("kept-tabs", Cause::Poll, self.keep_changed_tabs())
            | asked("notifications", Cause::Poll, self.poll_notifications())
            | asked("indicators", Cause::Poll, self.poll_indicators())
            | asked("side-panel", Cause::Poll, self.poll_side_panel());
        // The Task Manager reads the app's parts: kept fresh while it's open.
        self.refresh_task_data_if_watched();
        // The project services' background work, back here (a message, a comparison).
        let support = Arc::clone(&self.support);
        for service in &support.project_services {
            #[cfg(test)]
            {
                changed |= crate::modules::shared(|| service.poll(self));
            }
            #[cfg(not(test))]
            {
                changed |= service.poll(self);
            }
        }
        for tab in all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
            if let Some(v) = &mut tab.viewer {
                // A hidden view keeps up (polled), but redraws the window only when what the
                // tab bar shows of it changed (its unsaved mark): a request streaming, a
                // console running in a tab behind another doesn't redraw what's shown.
                let dirty = v.viewer.is_dirty();
                let icon = v.viewer.tab_icon();
                let polled = {
                    let _busy = kernel::probe::time(v.provider, "poll");
                    v.viewer.poll()
                };
                // What the tab bar shows of it changed (its unsaved mark, its icon: a
                // session fallen asleep shows a moon): drawn though the tab is behind others.
                let tab_changed = v.viewer.is_dirty() != dirty || v.viewer.tab_icon() != icon;
                changed |= asked(v.provider, Cause::Poll, polled && (v.shown || tab_changed));
            }
        }
        changed |= asked("toolbars", Cause::Poll, self.poll_toolbars());
        self.poll_view_notifications();
        changed
    }

    #[cfg(feature = "snapshot")]
    /// The project services' background work is done (snapshots wait for it): polled, so
    /// what it found shows. A project without a repository has no git work to wait for.
    /// Looked at before the poll: work ending between the two would otherwise count as
    /// settled before its result was taken.
    pub fn services_settled(&mut self) -> bool {
        let support = Arc::clone(&self.support);
        let id = workbench_model::WorkbenchHost::project_id(self);
        let busy = id.is_some_and(|id| support.project_services.iter().any(|s| s.busy(id)));
        self.poll_viewers();
        !busy
    }

    // ─── Editor groups (split) ───

    /// The project theme (from the session), if it has its own.
    pub fn project_theme(&self) -> Option<&str> {
        self.project_theme.as_deref()
    }

    pub fn set_project_theme(&mut self, theme: Option<String>) {
        self.project_theme = theme;
    }

    /// Closes the view that asked, done (the theme configurator, its theme saved or given
    /// up): the active tab, if it's a view.
    pub fn close_asking_view(&mut self) {
        if self.tabs.get(self.active).is_some_and(|t| t.viewer.is_some()) {
            self.close_tab(self.active);
        }
    }
}

impl Workbench {
    /// The right-click menu of the active tab's view at `p` (`None`: not over a view, or
    /// it has none): its rows' ids made the app's (`view-menu:` + the view's id).
    pub fn viewer_menu_at(&mut self, p: Point) -> Option<Vec<ui_workbench::MenuEntry>> {
        // A module's window over everything: its menu only (never what's under it).
        if let Some(menu) = self.modal_view_menu(p) {
            return menu.map(view_menu);
        }
        let v = self.tabs.get_mut(self.active)?.viewer.as_mut()?;
        if !v.viewer_visible() || !v.bounds.contains(p) {
            return None;
        }
        Self::focus_to(&mut self.focus, &mut self.focus_moves, Focus::Editor);
        let entries = v.viewer.context_menu(p)?;
        let on = (v.viewer.menu_targets(), v.viewer.menu_domain());
        Some(self.with_target_menus(view_menu(entries), on))
    }

    /// A view's menu `entries`, then, when it was opened on things other modules know (`on`:
    /// files or folders, and the view's domain), their menus for them (plan 108) after a
    /// separator, the menu's context now those things (their commands act on them); the
    /// view's own domain's menu left out (its rows already are the view's).
    pub(super) fn with_target_menus(
        &mut self,
        mut entries: Vec<ui_workbench::MenuEntry>,
        on: (Vec<workbench_model::Target>, Option<&'static str>),
    ) -> Vec<ui_workbench::MenuEntry> {
        let (targets, domain) = on;
        let Some(first) = targets.first() else { return entries };
        let place = workbench_model::MenuPlace::of_kind(first.kind);
        let mut context = workbench_model::ActionContext::new(place, targets);
        context.domain = domain;
        self.set_menu_context(Some(context));
        let theirs = self.contributed_menus_but(place, domain);
        if !theirs.is_empty() {
            entries.push(ui_workbench::MenuEntry::Separator);
            entries.extend(theirs);
        }
        entries
    }

    /// The menu a view asked for under a button of its own (its "Export ▾"), opened under
    /// it: the window over the editor's view, else the bottom window's while it has the
    /// keys (a command reached it), else the active tab's. `true` if there was one.
    pub(super) fn open_asked_view_menu(&mut self) -> bool {
        let modal = self.modal_view.as_mut().and_then(|m| m.viewer.take_menu());
        if let Some((anchor, entries)) = modal {
            self.open_context_menu(view_menu(entries), menu_under(anchor, self.scale));
            return true;
        }
        if self.focus == Focus::Panel && self.open_asked_tool_view_menu() {
            return true;
        }
        let asked = self
            .tabs
            .get_mut(self.active)
            .and_then(|t| t.viewer.as_mut())
            .and_then(|v| v.viewer.take_menu());
        let Some((anchor, entries)) = asked else { return false };
        self.open_context_menu(view_menu(entries), menu_under(anchor, self.scale));
        true
    }

    /// The menu the bottom window's current view asked for under a button of its own,
    /// opened under it, its rows coming back to that view: `true` if there was one.
    pub(super) fn open_asked_tool_view_menu(&mut self) -> bool {
        let asked = self.tools.panel_viewer().and_then(|v| v.take_menu());
        let Some((anchor, entries)) = asked else { return false };
        let entries = prefixed_menu(entries, super::TOOL_VIEW_MENU);
        self.open_context_menu(entries, menu_under(anchor, self.scale));
        true
    }

    /// A row of a view's menu chosen: sent to the view as a command, what it asks done.
    pub fn run_view_menu(&mut self, text: &mut TextSystem, id: &str) -> bool {
        if let Some(used) = self.modal_view_command(id) {
            self.take_modal_action(text);
            self.open_asked_view_menu();
            return used;
        }
        let used = self
            .tabs
            .get_mut(self.active)
            .and_then(|t| t.viewer.as_mut())
            .is_some_and(|v| v.viewer.command(id));
        self.take_viewer_action(text);
        // A row that opens another menu under the view's button (a choice with its own list).
        self.open_asked_view_menu();
        used
    }
}

/// The room between a view's button and the menu it opens under it (logical pixels).
const MENU_UNDER_GAP: f32 = 4.0;

/// Where a menu asked for under `anchor` opens (its top left corner).
pub(super) fn menu_under(anchor: Rect, scale: f32) -> Point {
    Point::new(anchor.min_x(), anchor.max_y() + MENU_UNDER_GAP * scale)
}

/// The prefix of a view's menu rows' ids among the app's menu commands.
pub const VIEW_MENU: &str = "view-menu:";

/// What a tab's menu row added by its view is prefixed with (then the tab's document, `:`,
/// the view's own id): it goes back to that view, whichever tab is active.
pub const TAB_VIEW_MENU: &str = "tab-view-menu:";

impl Workbench {
    /// The rows tab `i`'s view adds to its tab's menu, as the app's (back to it by
    /// [`TAB_VIEW_MENU`]).
    /// The domain tab `i`'s view is about (a version control's log says its own), if it says one.
    pub(super) fn tab_view_domain(&self, i: usize) -> Option<&'static str> {
        self.tabs.get(i)?.viewer.as_ref()?.viewer.menu_domain()
    }

    pub fn tab_view_menu(&self, i: usize) -> Vec<ui_workbench::MenuEntry> {
        let Some(tab) = self.tabs.get(i) else { return Vec::new() };
        let Some(viewer) = tab.viewer.as_ref() else { return Vec::new() };
        let prefix = format!("{TAB_VIEW_MENU}{}:", tab.doc.id().get());
        prefixed_menu(viewer.viewer.tab_menu(), &prefix)
    }

    /// A row of a tab's menu its view added (`<doc>:<id>`): back to that tab's view.
    pub fn run_tab_view_menu(&mut self, text: &mut TextSystem, row: &str) -> bool {
        let Some((doc, id)) = row.split_once(':') else { return false };
        let Some(i) = doc.parse().ok().and_then(|raw| self.tab_index_raw(raw)) else {
            return false;
        };
        // A row that brings its tab to the front first (its view says), as a click would.
        let activates = self
            .tabs
            .get(i)
            .and_then(|t| t.viewer.as_ref())
            .is_some_and(|v| v.viewer.tab_row_activates(id));
        if activates && i != self.active {
            self.activate(i);
        }
        let used = self
            .tabs
            .get_mut(i)
            .and_then(|t| t.viewer.as_mut())
            .is_some_and(|v| v.viewer.command(id));
        if i == self.active {
            self.take_viewer_action(text);
        }
        used
    }
}

/// A view's menu rows as the app's (each row's id the view's, prefixed): for a menu the app
/// opens on a view's behalf (its corner button's).
pub(super) fn view_menu_entries(
    entries: Vec<ui_workbench::ViewMenuEntry>,
) -> Vec<ui_workbench::MenuEntry> {
    view_menu(entries)
}

fn view_menu(entries: Vec<ui_workbench::ViewMenuEntry>) -> Vec<ui_workbench::MenuEntry> {
    prefixed_menu(entries, VIEW_MENU)
}

/// A view's menu rows as the app's, their ids behind `prefix` (where they go back to).
/// A view's row's keys: its own, else those its command has now in the keymap
/// (`RowLook::keys_of`).
pub(super) fn row_keys(shortcut: Option<String>, look: ui_workbench::RowLook) -> Option<String> {
    shortcut.or_else(|| {
        look.keys_of.and_then(|id| crate::commands::shortcut_label(command_model::CommandId(id)))
    })
}

pub(super) fn prefixed_menu(
    entries: Vec<ui_workbench::ViewMenuEntry>,
    prefix: &str,
) -> Vec<ui_workbench::MenuEntry> {
    use ui_workbench::{MenuEntry, ViewMenuEntry};
    entries
        .into_iter()
        .map(|e| match e {
            ViewMenuEntry::Item { id, label, shortcut, icon, look } => MenuEntry::Item {
                id: format!("{prefix}{id}"),
                label,
                shortcut: row_keys(shortcut, look),
                icon,
                on: None,
                look,
            },
            ViewMenuEntry::Submenu { label, icon, entries } => {
                MenuEntry::Submenu { label, icon, entries: prefixed_menu(entries, prefix) }
            }
            ViewMenuEntry::Separator => MenuEntry::Separator,
        })
        .collect()
}

#[cfg(any(test, feature = "snapshot"))]
impl Workbench {
    /// A point of the active tab's view, at fractions of its width and height.
    #[cfg(feature = "snapshot")]
    pub fn viewer_point(&self, x: f32, y: f32) -> Option<Point> {
        let b = self.tabs.get(self.active)?.viewer.as_ref()?.bounds;
        Some(Point::new(b.min_x() + b.size.width * x, b.min_y() + b.size.height * y))
    }

    /// The active tab's preview beside its text (snapshots: a CSV's data and text).
    pub fn set_viewer_mode_split(&mut self) {
        let (area, scale) = (self.editor_area, self.scale);
        if let Some(tab) = self.tabs.get_mut(self.active)
            && let Some(v) = &mut tab.viewer
            && v.kind == ui_workbench::ViewerKind::Preview
        {
            v.mode = ViewMode::Split;
            tab.sync_bounds(area, scale);
        }
    }
}

/// Tab `t` shows a module's view of files with `extension`.
fn is_view_of(t: &Tab, extension: &str) -> bool {
    t.viewer.is_some()
        && t.doc
            .path()
            .is_some_and(|p| is_virtual(p) && p.extension().is_some_and(|e| e == extension))
}

/// The tab's viewer (image, preview) and, for previews, the Editor / Split / Preview
/// switcher in the top-right corner.
pub(super) fn paint_viewer(
    (v, doc, extra): (&mut TabViewer, &Document, &[ui_workbench::corner_bar::CornerButton]),
    ((area, text_area), scale): ((Rect, Rect), f32),
    (painter, waker): (ui_workbench::Painter<'_>, Option<Arc<dyn Fn() + Send + Sync>>),
) -> Vec<Rect> {
    let ui_workbench::Painter { text, scene, palette, icons } = painter;
    let px = |x: f32| (x * scale).round();
    if v.viewer_visible() {
        // The preview gets the text only when the document changed.
        // A preview reading its file itself only hears whether the text is saved.
        if v.kind == ui_workbench::ViewerKind::Preview && v.viewer.reads_file() {
            v.viewer.tell_unsaved(doc.is_dirty());
        } else if v.kind == ui_workbench::ViewerKind::Preview
            && v.source_version != Some(doc.version())
        {
            v.viewer.set_source(&doc.buffer().text());
            v.source_version = Some(doc.version());
        }
        // Its separator dragged: painted at the width it was last laid out at, clipped to
        // its half (laid out again every so often, and once released).
        let live = v.split.live_width().filter(|_| v.splits());
        let bounds = live.map_or(v.bounds, |w| {
            Rect::new((v.bounds.min_x(), v.bounds.min_y()), (w, v.bounds.size.height))
        });
        let first = scene.layers().len();
        {
            // Timed for a profile: the view's own paint only.
            let _busy = kernel::probe::time(v.provider, "paint");
            v.viewer.paint(ui_workbench::ViewerPaint {
                bounds,
                scale,
                text,
                scene,
                palette,
                icons,
                focused: true,
                waker,
            });
        }
        // The view's color (its data source's): a thin strip along its top.
        if let Some(accent) = v.viewer.accent(palette) {
            let strip =
                Rect::new((v.bounds.min_x(), v.bounds.min_y()), (v.bounds.size.width, px(2.0)));
            scene.push_layer(None).quad(Quad::filled(strip, accent));
        }
        if live.is_some() {
            preview_split::clip_layers(scene, first, v.bounds);
        }
        // The separator over both halves (its handle reaches over them): painted after both.
        if v.splits() {
            v.split.splitter.set_style(SplitterStyle::from_palette(palette));
            v.split.splitter.paint(scene);
        }
    }
    v.toggles.clear();
    v.corner.clear();
    if v.kind != ui_workbench::ViewerKind::Preview {
        return Vec::new();
    }
    let modes = [
        (ViewMode::Editor, "view-editor"),
        (ViewMode::Split, "view-split"),
        (ViewMode::Preview, "view-preview"),
    ];
    // The view's own buttons after the modes (an engine's choice, "Open In ▾").
    let items = v.viewer.in_tab().map(|t| t.corner()).unwrap_or_default();
    let mut buttons: Vec<ui_workbench::corner_bar::CornerButton> = modes
        .iter()
        .map(|(mode, icon)| ui_workbench::corner_bar::CornerButton {
            icon,
            on: v.mode == *mode,
            menu: false,
        })
        .collect();
    buttons.extend(items.iter().map(|item| item.button));
    // Then the file's own corner buttons (the browsers): the caller keeps where they went.
    buttons.extend_from_slice(extra);
    // Split: in the text's half's corner (a page the system draws goes over anything the app
    // draws in its own half).
    // Split: in the text's own area's corner (a page the system draws goes over anything the
    // app draws in its half; the find bar, open, stays above it).
    let corner = if v.splits() { text_area } else { area };
    let painter = ui_workbench::Painter { text, scene, palette, icons };
    let mut rects = ui_workbench::corner_bar::paint((corner, scale), &buttons, painter).into_iter();
    v.toggles = rects.by_ref().zip(modes.map(|(mode, _)| mode)).collect();
    v.corner = rects.by_ref().zip(items).collect();
    rects.collect()
}

#[cfg(test)]
#[path = "../../tests/unit/workbench/viewers.rs"]
mod tests;

/// Whether `picture` is a page's at `area`'s size (a pixel or two apart, rounding): one
/// taken at another size isn't drawn, stretched or squeezed (its page moved under a window).
pub(crate) fn fits(picture: &render_api::ImageData, area: kernel::Rect) -> bool {
    (picture.width as f32 - area.size.width).abs() <= 2.0
        && (picture.height as f32 - area.size.height).abs() <= 2.0
}

/// A page's popup drawn over it (an open `<select>`'s list), for a page the app draws.
#[derive(Debug, Clone)]
pub struct PagePopup {
    pub page: u128,
    pub image: render_api::ImageData,
    /// Where (physical pixels in the page).
    pub at: kernel::Rect,
}

/// Where a view's page stands ([`Workbench::web_pages`]): its view not seen, seen with a
/// window over it (its picture drawn in its place), or seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sight {
    Away,
    Under,
    Shown,
}

impl From<bool> for Sight {
    fn from(seen: bool) -> Self {
        if seen { Sight::Shown } else { Sight::Away }
    }
}

/// `page` made to end `gap` above `window` when that stands over its lower half (else as
/// it is): a window that stays never hides a page.
pub(crate) fn above(page: kernel::Rect, window: kernel::Rect, gap: f32) -> kernel::Rect {
    let middle = page.min_y() + page.size.height / 2.0;
    if window.intersect(&page).is_none() || window.min_y() < middle {
        return page;
    }
    let height = (window.min_y() - gap - page.min_y()).max(0.0);
    kernel::Rect::new((page.min_x(), page.min_y()), (page.size.width, height))
}
