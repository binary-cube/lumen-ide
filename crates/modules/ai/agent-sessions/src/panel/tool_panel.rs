//! The panel's answers to the app: reading when shown, painting, the pointer, the keys,
//! the header's buttons, the menus and their commands.

use ui_components::ds::ScenePen;

use i18n::t;
use kernel::Point;
use ui_components::control::Control;
use ui_components::ds::Ctx;
use ui_components::{
    KeyReach, PanelButton, PanelContext, ToolPanel, ToolPanelAction, ViewMenuEntry, ViewerCursor,
    ViewerKey, ViewerPaint,
};

use crate::favorites::Label;
use ui_components::list_view::{DropInto, ListEvent};

use super::keys::RowId;
use super::rows::{self, source};
use super::{
    AGENTS_LIST, CHOOSE, COPY, DONE, FAVORITE, FOLDER_DELETE, FOLDER_RENAME, LABEL, NEW,
    NEW_FOLDER, NEW_WITH, ONLY_FAVORITES, OPEN_CHAT, OPEN_TERMINAL, PIN, REFRESH, RENAME,
    RENAME_FIELD, Row, SEARCH_FIELD, SessionsPanel, UNREAD,
};

impl ToolPanel for SessionsPanel {
    fn update(&mut self, _ctx: &PanelContext<'_>) {}

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(workbench_model::LoadedData(loaded)) = data.downcast_ref() {
            let offered = agents::by_id(loaded.all());
            self.planned = agents::planned(loaded.all(), &offered);
            self.agents = Some(offered);
            return;
        }
        let Some(view) = data.downcast_ref::<workbench_model::ProjectView>() else { return };
        self.project = view.project;
        let root = view.queries.as_ref().map(|q| q.root());
        if root != self.root {
            self.root = root;
            self.sessions.clear();
            self.more = false;
            self.read_at = None;
            self.reading = reactive::Store::default();
        }
    }

    /// A read come in; a session the follower saw change (found, renamed): read again now.
    fn poll(&mut self) -> bool {
        let changes = crate::follow::changes();
        if changes != self.followed {
            self.followed = changes;
            self.read();
        }
        self.take_read()
    }

    /// Hidden: the read going on given up (asked again when shown).
    fn parked(&mut self) {
        self.reading = reactive::Store::default();
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        // Whether its rows have the keyboard: the app's word (the chosen row's accent).
        self.tree.0.list_mut().cursor_mut().follow_focus(ctx.focused);
        self.paint_panel(&mut ctx);
        self.frames().ask(ctx.scene, "agent-sessions");
        // The agents' list, over everything, under its field.
        if let Some(anchor) = self.filter_field
            && self.filter_list.is_open()
        {
            let ds = Ctx::new(ctx.palette, ctx.scale);
            let bounds = ctx.bounds;
            self.filter_list.paint(
                &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
                (anchor, bounds),
                "",
            );
        } else {
            self.filter_list.close();
        }
    }

    fn scroll(&mut self, dy: f32) -> bool {
        // The agents' list open takes the wheel (whether or not the mouse reached it yet).
        if self.filter_list.is_open() {
            return self
                .with_controls(|c, parts| c.wheel(parts, (0.0, dy)))
                .is_some_and(|(_, m)| m);
        }
        self.tree.0.list_mut().scroll(dy)
    }

    fn click(&mut self, p: Point) -> Option<ToolPanelAction> {
        // The parts first: the agents' list open (a row, or closed by a click outside), the
        // renamed row's field (the caret moved), the search (the keys to it). A press beside
        // them takes the keys from the search.
        match self.with_controls(|c, parts| c.press(parts, p, 1)) {
            Some((AGENTS_LIST, _)) => {
                let event = self.list_event.take();
                self.filter_list_event(event);
                return None;
            }
            // Pressed elsewhere than in the renamed row: the name's given (its × pressed:
            // searched again).
            Some((SEARCH_FIELD, _)) => {
                self.finish_rename();
                self.follow(SEARCH_FIELD);
                return None;
            }
            Some(_) => return None,
            None => {}
        }
        // Renaming: a click elsewhere gives the name.
        self.finish_rename();
        // The agents' filter: its list, under it.
        if let Some(anchor) = self.filter_field.filter(|r| r.contains(p)) {
            if anchor.size.width > 0.0 {
                self.open_agent_filter();
            }
            return None;
        }
        // A row's star: added to the favorites or taken off (the session isn't opened).
        if let Some(star) = self.star_at(p) {
            self.toggle_star(star);
            return None;
        }
        // A row's "⋮": its menu, under it.
        if let Some((i, anchor)) = self.more_at(p) {
            let entries = self.session_menu(i)?;
            return Some(ToolPanelAction::MenuUnder { anchor, entries });
        }
        // The rows' (their bar, a row): a session opened on letting go (unless it's dragged
        // into a folder meanwhile), a folder opened or closed, more read.
        let source = source!(self);
        self.tree.0.press(p, &source);
        None
    }

    fn drag(&mut self, p: Point) -> bool {
        if let Some((_, moved)) = self.with_controls(|c, parts| c.drag(parts, p)) {
            return moved;
        }
        // A session goes into a folder (onto it or one of its sessions), or out of any.
        let accepts = |from: &RowId, into: &DropInto<RowId>| {
            matches!(from, RowId::Session(..))
                && matches!(into, DropInto::Folder(RowId::Folder(_)) | DropInto::Top)
        };
        let source = source!(self);
        self.tree.0.drag(p, &source, &accepts)
    }

    /// Let go: a session dragged goes where it was dropped; a row pressed and not moved is
    /// opened (a session's terminal asked for, a folder opened or closed).
    fn release(&mut self) -> bool {
        if let Some((_, changed)) = self.with_controls(|c, parts| c.release(parts)) {
            return changed;
        }
        let source = source!(self);
        let released = self.tree.0.release(&source);
        match released.event {
            Some(ListEvent::Dropped { from: RowId::Session(agent, id), into }) => {
                let folder = match &into {
                    DropInto::Folder(RowId::Folder(folder)) => Some(folder.as_str()),
                    _ => None,
                };
                if let Some(project) = self.project {
                    crate::folders::move_to((project, agent, &id), folder);
                }
            }
            Some(ListEvent::Chosen(id) | ListEvent::Opened(id)) => self.open_row(&id, false),
            Some(ListEvent::Toggled(id)) => self.toggle_folder(&id),
            _ => {}
        }
        released.held
    }

    fn hover(&mut self, p: Point) -> bool {
        let mut changed = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        // The agents' list open: the rows under it aren't hovered.
        if self.filter_list.is_open() {
            return changed | self.tree.0.hover_out();
        }
        changed |= match self.list.contains(p) {
            true => self.tree.0.hover(p),
            false => self.tree.0.hover_out(),
        };
        let row = self.row_index(p).and_then(|n| self.row_id(n));
        let more = self.more_on(p, row.as_ref()).is_some();
        let pointer = rows::Pointer { row, star: self.star_at(p), more };
        let filter = self.filter_field.is_some_and(|r| r.contains(p));
        changed |= filter != self.hover_filter || pointer != self.pointer;
        self.hover_filter = filter;
        self.pointer = pointer;
        changed
    }

    /// Clicked into (or a session renamed), it takes the keys (its rows stay the mouse's).
    fn takes_keys(&self) -> bool {
        self.typing() || self.renaming.is_some() || self.filter_list.is_open()
    }

    fn wants_text(&self) -> bool {
        self.typing() || self.renaming.is_some() || self.filter_list.searches()
    }

    /// To the field with the keys (the renamed row's, the search), the agents' list open or
    /// not (what's typed isn't the list's).
    fn text_input(&mut self, typed: &str) -> bool {
        let Some(part) = self.with_controls(|c, parts| c.text(parts, typed)) else {
            return false;
        };
        self.follow(part);
        true
    }

    /// What the field with the keys has selected (lent read-only as the bare field, whose
    /// selection reads as its part's).
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| match i {
            RENAME_FIELD => self.tree.0.list().field().map(|f| f as &dyn Control),
            SEARCH_FIELD => Some(&self.query as &dyn Control),
            _ => None,
        })
    }

    /// To the part with the keys: the agents' list open, else the renamed row's field or
    /// the search.
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // Tab: from the search to the rows and back (a name typed, the agents' list open:
        // theirs).
        if self.renaming.is_none()
            && !self.filter_list.is_open()
            && let Some(to_search) = ui_components::row_keys::tab_between(key, self.typing())
        {
            self.keys_to_search(to_search);
            // To the rows: theirs now, as a click on one gives them.
            if !to_search {
                self.tree.0.list_mut().cursor_mut().take_keys();
            }
            return true;
        }
        let Some(part) = self.with_controls(|c, parts| c.key(parts, key, reach)) else {
            // No field has them: the rows'.
            return self.row_key(key);
        };
        self.follow(part);
        true
    }

    fn focus_lost(&mut self) {
        self.with_controls(|c, parts| c.focus(parts, None));
        self.finish_rename();
        self.tree.0.list_mut().focus_lost();
    }

    /// Typing on its rows starts the search.
    fn text_on_rows(&mut self, text: &str) -> bool {
        self.search_from_rows(text)
    }

    /// A session continued from the keys: its terminal takes the keyboard.
    fn keeps_keyboard(&mut self) -> bool {
        self.tree.0.list_mut().keeps_keyboard()
    }

    fn clickable(&self, p: Point) -> bool {
        self.row_index(p).is_some_and(|n| !matches!(self.rows.get(n), Some(Row::Missing(_))))
            || self.star_at(p).is_some()
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // The agents' list open: its own cursor, never what's under it.
        if self.filter_list.is_open() {
            return Some(self.filter_list.cursor_at(p).unwrap_or(ViewerCursor::Arrow));
        }
        // The list's bar, under the mouse or held: its own cursor, never the rows' or the
        // fields' it's dragged over.
        let list = self.tree.0.list();
        if list.on_bar(p) || list.holds_bar() {
            return Some(ui_components::scrollbar::CURSOR);
        }
        if self.field.contains(p) {
            return Control::cursor(&self.query, p);
        }
        if list.editing_at().is_some_and(|r| r.contains(p)) {
            return Some(ViewerCursor::Text);
        }
        self.controls.cursor_or(p, || self.clickable(p).then_some(ViewerCursor::Pointer))
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::tooltip::Tip> {
        use ui_components::tooltip::Tip;
        if let Some((_, rect)) = self.more_at(p) {
            return Some(Tip::new(rect, t("agents.more_actions")));
        }
        // A star says what a click does.
        if let Some(star) = self.star_at(p) {
            let key = if self.starred(star) { "agents.unfavorite" } else { "agents.favorite" };
            let list = self.tree.0.list();
            let rect = list.decoration_at(p).map(|(.., r)| r).or(list.icon_at(p).map(|(_, r)| r));
            return Some(Tip::new(rect?, t(key)));
        }
        let n = self.row_index(p)?;
        // What a session's terminal holds: open (its memory once measured), or asleep.
        if let Some((_, k, rect)) = self.tree.0.list().decoration_at(p)
            && (k == rows::HELD || k == rows::RUNNING)
            && let Some(state) = self.held_at(n)
        {
            let tip = match (state.asleep, state.memory) {
                (true, _) => t("agents.asleep"),
                (false, Some(memory)) => {
                    let size = i18n::bytes(memory);
                    i18n::tr!("agents.memory", size = size.as_str())
                }
                (false, None) => t("agents.open"),
            };
            return Some(Tip::new(rect, tip));
        }
        let label = match self.rows.get(n)? {
            Row::Session { i, .. } => self.sessions.get(*i)?.title.clone(),
            Row::Folder(f) => self.folders.get(*f)?.name.clone(),
            Row::Missing(_) | Row::More => return None,
        };
        let drawn = self.tree.0.list().drawn().iter();
        let (rect, _) = drawn.into_iter().find(|(r, _)| r.contains(p))?;
        Some(Tip::new(*rect, label))
    }

    fn header(&self) -> Option<Vec<PanelButton>> {
        let button = |id, icon, key: &str| PanelButton { id, icon, tooltip: t(key), group: 0 };
        let mut buttons = vec![button(REFRESH, "refresh", "agents.refresh")];
        if self.project.is_some() {
            buttons.insert(0, button(NEW_FOLDER, "folder-plus", "agents.new_folder"));
        }
        // The filter: a full star while only the favorites are listed.
        let (icon, key) = if self.only_favorites {
            (crate::FAVORITE_ON_ICON, "agents.all_sessions")
        } else {
            (crate::FAVORITE_ICON, "agents.only_favorites")
        };
        buttons.insert(0, button(ONLY_FAVORITES, icon, key));
        let offered = self.agents.as_ref().is_some_and(|agents| !agents.is_empty());
        if self.root.is_some() && offered {
            buttons.insert(0, button(CHOOSE, "chevron-down", "agents.choose"));
            buttons.insert(0, button(NEW, "plus", "agents.new"));
        }
        Some(buttons)
    }

    fn header_action(&mut self, id: &str) -> Option<ToolPanelAction> {
        match id {
            ONLY_FAVORITES => {
                self.only_favorites = !self.only_favorites;
                self.shown_for = None;
                self.tree.0.list_mut().scroll_to(0.0);
                None
            }
            REFRESH => {
                self.read_at = None;
                self.read();
                None
            }
            // The agent chosen starts; none installed: which one, from the list.
            NEW => match self.chosen() {
                Some(agent) => {
                    self.start(&agent);
                    self.action.take()
                }
                None => Some(ToolPanelAction::Menu(self.agents_menu())),
            },
            CHOOSE => Some(ToolPanelAction::Menu(self.agents_menu())),
            NEW_FOLDER => {
                self.new_folder(|_, _| {});
                None
            }
            _ => None,
        }
    }

    /// A session's own menu: open it as a conversation (when they're shown) or in a terminal.
    fn menu_at(&mut self, p: Point) -> Option<Vec<ViewMenuEntry>> {
        // A missing favorite's: taken off the list.
        if let Some(n) = self.missing_at(p) {
            self.menu_favorite = Some(self.missing[n].clone());
            self.menu_on = None;
            let off = ViewMenuEntry::item(FAVORITE, t("agents.unfavorite")).with_icon("x");
            return Some(vec![off]);
        }
        // A folder's: renamed, deleted; a new one beside it.
        if let Some(f) = self.folder_at(p) {
            self.menu_folder = self.folders.get(f).map(|f| f.id.clone());
            self.menu_on = None;
            return Some(vec![
                ViewMenuEntry::item(FOLDER_RENAME, t("agents.rename_folder"))
                    .with_icon("text-cursor"),
                ViewMenuEntry::item(FOLDER_DELETE, t("agents.delete_folder")).with_icon("trash"),
                ViewMenuEntry::Separator,
                ViewMenuEntry::item(NEW_FOLDER, t("agents.new_folder")).with_icon("folder-plus"),
            ]);
        }
        // Below the rows: a new folder.
        let Some(i) = self.row_at(p) else {
            return (self.project.is_some() && self.list.contains(p)).then(|| {
                vec![
                    ViewMenuEntry::item(NEW_FOLDER, t("agents.new_folder"))
                        .with_icon("folder-plus"),
                ]
            });
        };
        self.session_menu(i)
    }

    /// An edit command for the field with the keys (⌘A, ⌘X, ⌘Z, ⇧⌘Z): the renamed row's,
    /// the search while it's typed in; the agents' list open takes none (they go on to it).
    fn command(&mut self, id: &str) -> bool {
        let listed = self.filter_list.is_open();
        let taken = self.with_controls(|c, parts| {
            c.command(parts, id).or_else(|| {
                let under = c.focused().filter(|_| listed)?;
                parts.get_mut(under)?.command(id).then_some(under)
            })
        });
        let Some(part) = taken else { return false };
        self.follow(part);
        true
    }

    fn menu_command(&mut self, id: &str) -> bool {
        if self.folder_command(id) {
            return true;
        }
        // A session's marks, its rename, what's copied of it.
        if let Some(what) = id.strip_prefix(COPY) {
            self.copy(what);
            return true;
        }
        if id == RENAME {
            if let Some(i) = self.menu_session() {
                self.start_rename(i);
            }
            return true;
        }
        if id == PIN || id == DONE || id == UNREAD || id.starts_with(LABEL) {
            let (Some(project), Some((agent, session))) = (self.project, self.menu_on.clone())
            else {
                return false;
            };
            let label = id.strip_prefix(LABEL).map(Label::from_key);
            crate::favorites::mark((project, agent, &session), |m| match label {
                Some(label) => m.label = label,
                None if id == PIN => m.pinned = !m.pinned,
                None if id == DONE => m.done = !m.done,
                None => m.unread = !m.unread,
            });
            return true;
        }
        // Added to the favorites, or taken off them.
        if id == FAVORITE {
            let (Some(project), Some(f)) = (self.project, self.menu_favorite.take()) else {
                return false;
            };
            crate::favorites::toggle((project, &f.agent, &f.id), &f.title);
            return true;
        }
        if id == super::SLEEP || id == super::WAKE {
            if let Some((agent, session)) = self.menu_on.take() {
                if id == super::SLEEP {
                    self.sleep(agent, &session);
                } else {
                    self.wake(agent, &session);
                }
            }
            return true;
        }
        if let Some((agent, session)) =
            self.menu_on.take().filter(|_| id == OPEN_CHAT || id == OPEN_TERMINAL)
        {
            let at = self.sessions.iter().position(|s| s.agent == agent && s.id == session);
            if let Some(i) = at {
                self.resume(i, id == OPEN_TERMINAL);
            }
            return true;
        }
        let Some(agent) = id.strip_prefix(NEW_WITH) else { return false };
        let Some(agent) = self.agents().into_iter().find(|a| a.id() == agent && a.installed())
        else {
            return false;
        };
        self.start(&agent);
        true
    }

    fn take_action(&mut self) -> Option<ToolPanelAction> {
        self.action.take()
    }

    // Its tree asks for its own frames while it's drawn (a fold, a drag at an edge, its
    // scrollbar fading).

    fn purge(&mut self) {
        self.read_at = None;
    }
}

impl SessionsPanel {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.reading.model().reading.is_some() && self.read_at.is_none()
    }
}
