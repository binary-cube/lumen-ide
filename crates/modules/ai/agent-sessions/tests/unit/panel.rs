use super::*;
use crate::favorites::Label;
use ui_components::{KeyReach, ToolPanel, ViewMenuEntry, ViewerCursor, ViewerKey};

/// An agent of the test: its sessions given, its launches plain.
#[derive(Debug)]
struct Fake(Vec<AgentSession>);

impl AgentProvider for Fake {
    fn id(&self) -> &'static str {
        "fake"
    }
    fn name(&self) -> String {
        "Fake".into()
    }
    fn icon(&self) -> &'static str {
        "sparkles"
    }
    fn detect(&self) -> Option<agents::AgentInstall> {
        None
    }
    fn sessions(&self, _root: &Path, limit: usize) -> Vec<AgentSession> {
        self.0.iter().take(limit).cloned().collect()
    }
    fn new_session(&self, root: &Path) -> agents::Launch {
        agents::Launch::new("fake", &[], Some(root))
    }
    fn resume(&self, session: &AgentSession) -> agents::Launch {
        agents::Launch::new("fake", &["--resume", &session.id], Some(&session.folder))
    }
}

pub(super) fn session(id: &str, active: i64) -> AgentSession {
    AgentSession {
        agent: "fake",
        id: id.into(),
        title: format!("session {id}"),
        folder: PathBuf::from("/p"),
        started: None,
        active,
        file: None,
    }
}

/// Every agent's sessions, the most recently active first, cut at the limit (saying more).
#[test]
fn the_sessions_come_newest_first_up_to_the_limit() {
    let agents: Vec<Arc<dyn AgentProvider>> =
        vec![Arc::new(Fake(vec![session("a", 10), session("b", 30), session("c", 20)]))];
    let asked =
        |limit| ReadAsked { agents: agents.clone(), root: "/p".into(), limit, project: None };
    let found = crate::application::sessions_read::gather(&asked(2));
    let ids: Vec<&str> = found.sessions.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["b", "c"]);
    assert!(found.more);
    assert!(!crate::application::sessions_read::gather(&asked(5)).more);
}

/// A click on a session asks for it in a terminal tab of the editor, resumed by its agent,
/// called by its title, with its agent's icon; "+" with one agent starts a new one.
#[test]
fn a_session_is_taken_up_again_in_a_terminal_tab() {
    let fake: Arc<dyn AgentProvider> = Arc::new(Fake(vec![session("a", 10)]));
    let mut panel = SessionsPanel::with_agents(vec![fake]);
    panel.chats = Some(false);
    panel.root = Some(PathBuf::from("/p"));
    panel.sessions = vec![session("a", 10)];
    panel.read_at = Some(Instant::now());
    panel.list = Rect::new((0.0, 0.0), (300.0, 400.0));
    panel.filter();
    let asked = |action: Option<ToolPanelAction>| match action {
        Some(ToolPanelAction::View(ViewerAction::Ask(asked))) => format!("{asked:?}"),
        other => panic!("not a request: {other:?}"),
    };
    assert!(panel.click(Point::new(50.0, 10.0)).is_none(), "opened on letting go");
    assert!(panel.release());
    let text = asked(panel.take_action());
    assert!(text.contains("--resume") && text.contains("\"a\""), "{text}");
    assert!(text.contains("sparkles"), "its agent's icon on its tab: {text}");
    assert!(text.contains("session a") && text.contains("Editor"), "{text}");
    let text = asked(panel.header_action(NEW));
    assert!(text.contains("Fake") && !text.contains("--resume"), "{text}");
    assert!(panel.header().unwrap().iter().any(|b| b.id == NEW));
}

/// With conversations shown, a click still takes the session up in a terminal; its menu
/// opens it as a conversation (the session's id, in the project).
#[test]
fn a_session_opens_as_a_conversation_from_its_menu() {
    let fake: Arc<dyn AgentProvider> = Arc::new(Fake(vec![session("a", 10)]));
    let mut panel = SessionsPanel::with_agents(vec![fake]);
    panel.chats = Some(true);
    panel.root = Some(PathBuf::from("/p"));
    panel.sessions = vec![session("a", 10)];
    panel.read_at = Some(Instant::now());
    panel.list = Rect::new((0.0, 0.0), (300.0, 400.0));
    panel.filter();
    let asked = |action: Option<ToolPanelAction>| match action {
        Some(ToolPanelAction::View(ViewerAction::Ask(asked))) => format!("{asked:?}"),
        other => panic!("not a request: {other:?}"),
    };
    panel.click(Point::new(50.0, 10.0));
    panel.release();
    let text = asked(panel.take_action());
    assert!(text.starts_with("RunInTerminal") && text.contains("--resume"), "{text}");
    let menu = panel.menu_at(Point::new(50.0, 10.0)).unwrap();
    let ids: Vec<&str> = menu
        .iter()
        .filter_map(|e| match e {
            ViewMenuEntry::Item { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(ids, [OPEN_TERMINAL, OPEN_CHAT, PIN, DONE, UNREAD, FAVORITE, RENAME]);
    assert!(panel.menu_command(OPEN_CHAT));
    let text = asked(panel.take_action());
    assert!(text.starts_with("OpenAgentChat") && text.contains("Some(\"a\")"), "{text}");
}

/// The search narrows the list by every word of the titles, in any case; Esc empties it,
/// then gives the keys back.
#[test]
fn the_search_narrows_the_sessions_by_their_titles() {
    let mut panel = SessionsPanel::with_agents(Vec::new());
    panel.sessions = vec![session("a", 3), session("b", 2), session("c", 1)];
    panel.sessions[0].title = "Matching system".into();
    panel.sessions[1].title = "Advert markdown".into();
    panel.sessions[2].title = "Matching bugs in markdown".into();
    panel.field = Rect::new((0.0, 0.0), (200.0, 30.0));
    panel.filter();
    assert_eq!(panel.shown, [0, 1, 2]);
    panel.click(Point::new(10.0, 10.0));
    assert!(panel.wants_text());
    panel.text_input("MATCHING");
    panel.filter();
    assert_eq!(panel.shown, [0, 2]);
    panel.text_input(" mark");
    panel.filter();
    assert_eq!(panel.shown, [2]);
    assert_eq!(panel.limit, SEARCHED, "all of them looked through");
    assert!(panel.edit_key_with(ViewerKey::Escape, KeyReach::default()));
    panel.filter();
    assert_eq!(panel.shown.len(), 3);
    assert!(panel.edit_key_with(ViewerKey::Escape, KeyReach::default()));
    assert!(!panel.wants_text());
}

/// Favorites first, with the missing ones above them; the menu adds or takes off.
#[test]
fn favorites_come_first() {
    let project = kernel::ProjectId::new();
    let mut panel = SessionsPanel::with_agents(Vec::new());
    panel.project = Some(project);
    panel.sessions = vec![session("a", 3), session("b", 2), session("c", 1)];
    panel.read_at = Some(Instant::now());
    panel.list = Rect::new((0.0, 0.0), (300.0, 400.0));
    crate::favorites::toggle((project, "fake", "c"), "session c");
    crate::favorites::toggle((project, "fake", "gone"), "Old work");
    crate::favorites::seen(project, &[("fake", "a"), ("fake", "b"), ("fake", "c")]);
    panel.filter();
    assert_eq!(panel.missing.len(), 1, "the one gone, first");
    assert_eq!(panel.shown, [2, 0, 1], "the favorite first, then the rest");
    // Row 0: the missing one (no session); row 1: "c".
    let row = |n: f32| Point::new(50.0, n * ROW + 5.0);
    assert_eq!(panel.row_at(row(0.0)), None);
    assert_eq!(panel.missing_at(row(0.0)), Some(0));
    assert_eq!(panel.row_at(row(1.0)), Some(2));
    // Its menu takes "a" in.
    assert!(panel.menu_at(row(2.0)).is_some());
    assert!(panel.menu_command(FAVORITE));
    panel.filter();
    assert_eq!(panel.shown, [0, 2, 1], "both favorites first, in the read's order");
}

/// ⌘A in its search selects what's typed (then typed over); ⌘Z takes the typing back.
#[test]
fn its_search_takes_the_edit_commands() {
    let mut panel = SessionsPanel::default();
    panel.keys_to_search(true);
    assert!(panel.text_input("czcz"));
    assert!(ToolPanel::command(&mut panel, "select_all"));
    assert_eq!(panel.selected_text().as_deref(), Some("czcz"));
    assert!(panel.text_input("new"));
    assert_eq!(panel.query.text(), "new");
    assert!(ToolPanel::command(&mut panel, "undo"));
    panel.keys_to_search(false);
    assert!(!ToolPanel::command(&mut panel, "select_all"), "not typed in: not its");
}

/// The search is the app's field: typed into, ⌘A selects it, × (drawn with text) empties it
/// and the list is searched again; only the field with the keys shows its caret (the rename's
/// field and the search never both).
#[test]
fn its_search_is_the_app_s_field_with_one_focus() {
    let mut panel = listed(vec![session("a", 3), session("b", 2)]);
    painted(&mut panel, 300.0, 400.0);
    let field = panel.field;
    let inside = Point::new(field.min_x() + 30.0, field.min_y() + field.size.height / 2.0);
    assert!(panel.click(inside).is_none());
    assert!(panel.typing(), "pressed: the search has the keys");
    assert!(panel.text_input("session b"));
    panel.filter();
    assert_eq!(panel.shown, [1]);
    assert!(ToolPanel::command(&mut panel, "select_all"));
    assert_eq!(panel.selected_text().as_deref(), Some("session b"));
    // Renaming a row: its field has the keys, the search none (one caret).
    panel.start_rename(0);
    assert_eq!(panel.controls.focused(), Some(RENAME_FIELD));
    assert!(!panel.typing(), "the search lost its caret");
    assert!(panel.text_input("x"));
    assert_eq!(panel.query.text(), "session b", "the search untouched");
    panel.finish_rename();
    // × empties it and the list is searched again.
    painted(&mut panel, 300.0, 400.0);
    panel.hovered = Some(0);
    let clear = Point::new(field.max_x() - 17.0, field.min_y() + field.size.height / 2.0);
    assert_eq!(panel.cursor_at(clear), Some(ViewerCursor::Pointer), "× is a hand");
    assert!(panel.click(clear).is_none());
    assert_eq!(panel.query.text(), "");
    assert_eq!(panel.hovered, None, "searched again");
    panel.filter();
    assert_eq!(panel.shown.len(), 2);
}

/// A row's star adds its session to the favorites (and says so in its tooltip), clicked
/// again takes it off, without opening it; the header's star lists only the favorites.
#[test]
fn a_row_s_star_and_the_favorites_filter() {
    let project = kernel::ProjectId::new();
    let mut panel = SessionsPanel::with_agents(Vec::new());
    panel.project = Some(project);
    panel.sessions = vec![session("a", 3), session("b", 2)];
    panel.read_at = Some(Instant::now());
    panel.list = Rect::new((0.0, 0.0), (300.0, 400.0));
    panel.filter();
    // The stars as the rows were drawn: one per row, in one column.
    let star = |row: f32| Rect::new((240.0, row * ROW + 4.0), (24.0, 24.0));
    panel.stars = vec![(star(0.0), Star::Session(0)), (star(1.0), Star::Session(1))];
    let on = |row: f32| Point::new(250.0, row * ROW + 14.0);
    assert_eq!(panel.tooltip_at(on(1.0)).map(|t| t.label), Some(t("agents.favorite")));
    assert!(panel.click(on(1.0)).is_none(), "nothing opened");
    panel.filter();
    assert_eq!(panel.shown, [1, 0], "now a favorite: first");
    // Only the favorites.
    assert!(panel.header_action(ONLY_FAVORITES).is_none());
    panel.filter();
    assert_eq!(panel.shown, [1]);
    assert!(panel.header().unwrap().iter().any(|b| b.icon == crate::FAVORITE_ON_ICON));
    panel.stars = vec![(star(0.0), Star::Session(1))];
    assert_eq!(panel.tooltip_at(on(0.0)).map(|t| t.label), Some(t("agents.unfavorite")));
    assert!(panel.click(on(0.0)).is_none());
    panel.filter();
    assert!(panel.shown.is_empty(), "taken off: none left to list");
}

/// A panel over `sessions` of the fake agent, listed.
pub(super) fn listed(sessions: Vec<AgentSession>) -> SessionsPanel {
    let fake: Arc<dyn AgentProvider> = Arc::new(Fake(sessions.clone()));
    let mut panel = SessionsPanel::with_agents(vec![fake]);
    panel.chats = Some(false);
    panel.project = Some(kernel::ProjectId::new());
    panel.root = Some(PathBuf::from("/p"));
    panel.sessions = sessions;
    panel.read_at = Some(Instant::now());
    panel.list = Rect::new((0.0, 0.0), (300.0, 400.0));
    panel.filter();
    panel
}

/// The row under the mouse shows its "⋮" (in its age's place): a click opens its menu under
/// it, without opening the session; it says what it is.
#[test]
fn a_row_s_more_button_opens_its_menu() {
    let mut panel = listed(vec![session("a", 3)]);
    let button = Rect::new((270.0, 4.0), (22.0, 22.0));
    panel.more_button = Some((button, 0));
    let on = Point::new(280.0, 14.0);
    assert!(panel.hover(on) && panel.hover_more);
    assert_eq!(panel.tooltip_at(on).map(|t| t.label), Some(t("agents.more_actions")));
    match panel.click(on) {
        Some(ToolPanelAction::MenuUnder { anchor, entries }) => {
            assert_eq!(anchor, button);
            assert!(
                entries.iter().any(|e| matches!(e, ViewMenuEntry::Item { id, .. } if id == DONE))
            );
        }
        other => panic!("not its menu: {other:?}"),
    }
}

/// Marked done: after the others, dimmed; unread: cleared once it's opened; a color label
/// chosen, then back to none — each kept for the project.
#[test]
fn a_session_is_marked_from_its_menu() {
    let mut panel = listed(vec![session("a", 3), session("b", 2)]);
    let project = panel.project.unwrap();
    let row = |n: f32| Point::new(50.0, n * ROW + 5.0);
    panel.menu_at(row(0.0)).unwrap();
    assert!(panel.menu_command(DONE));
    panel.filter();
    assert_eq!(panel.shown, [1, 0], "done: after the others");
    panel.menu_at(row(1.0)).unwrap();
    assert!(panel.menu_command(&format!("{LABEL}green")));
    panel.menu_at(row(1.0)).unwrap();
    assert!(panel.menu_command(UNREAD));
    panel.filter();
    let mark = panel.marked[0].clone().unwrap();
    assert!(mark.done && mark.unread && mark.label == Some(Label::Green));
    // Its menu says how it stands: the label checked, "not done", "read".
    let menu = panel.menu_at(row(1.0)).unwrap();
    let labels = menu.iter().find_map(|e| match e {
        ViewMenuEntry::Submenu { entries, .. } if entries.len() > 4 => Some(entries.clone()),
        _ => None,
    });
    let green = labels.unwrap().into_iter().find_map(|e| match e {
        ViewMenuEntry::Item { id, look, .. } if id == format!("{LABEL}green") => Some(look),
        _ => None,
    });
    assert!(green.is_some_and(|l| l.checked && l.swatch.is_some()));
    // Opened: read.
    panel.resume(0, true);
    panel.filter();
    assert!(!panel.marked[0].as_ref().unwrap().unread);
    panel.menu_at(row(1.0)).unwrap();
    assert!(panel.menu_command(LABEL));
    panel.menu_at(row(1.0)).unwrap();
    assert!(panel.menu_command(DONE));
    panel.filter();
    assert!(crate::favorites::marks(project).is_empty(), "nothing marked: not kept");
}

/// An agent that can't rename its sessions: its menu's "Rename" greyed out. One that can:
/// the title typed in the row, ↵ gives it (shown at once); Esc leaves it as it was.
#[test]
fn a_session_is_renamed_in_its_row() {
    let mut panel = listed(vec![session("a", 3)]);
    let menu = panel.menu_at(Point::new(50.0, 5.0)).unwrap();
    let rename = menu.iter().find_map(|e| match e {
        ViewMenuEntry::Item { id, look, .. } if id == RENAME => Some(*look),
        _ => None,
    });
    assert!(rename.is_some_and(|l| l.disabled), "the fake agent can't rename");
    // Renamed in the row (as its menu would, for an agent that can).
    panel.start_rename(0);
    assert!(panel.wants_text() && panel.takes_keys());
    assert_eq!(panel.selected_text().as_deref(), Some("session a"), "its title, selected");
    assert!(panel.text_input("Matching"));
    assert!(panel.edit_key_with(ViewerKey::Enter, KeyReach::default()));
    assert!(panel.renaming.is_none());
    assert_eq!(panel.sessions[0].title, "Matching", "shown at once");
    assert_eq!(panel.retitled.len(), 1, "kept until the agent's files say it");
    panel.start_rename(0);
    panel.text_input("Other");
    assert!(panel.edit_key_with(ViewerKey::Escape, KeyReach::default()));
    assert_eq!(panel.sessions[0].title, "Matching", "Esc: as it was");
}

/// "+" starts the agent chosen; its chooser lists the agents, one not installed greyed out,
/// the chosen one checked.
#[test]
fn the_agent_chooser_greys_out_what_can_t_start() {
    #[derive(Debug)]
    struct Missing;
    impl AgentProvider for Missing {
        fn id(&self) -> &'static str {
            "missing"
        }
        fn name(&self) -> String {
            "Missing".into()
        }
        fn icon(&self) -> &'static str {
            "x"
        }
        fn detect(&self) -> Option<agents::AgentInstall> {
            None
        }
        fn installed(&self) -> bool {
            false
        }
        fn sessions(&self, _root: &Path, _limit: usize) -> Vec<AgentSession> {
            Vec::new()
        }
        fn new_session(&self, root: &Path) -> agents::Launch {
            agents::Launch::new("missing", &[], Some(root))
        }
        fn resume(&self, session: &AgentSession) -> agents::Launch {
            agents::Launch::new("missing", &[], Some(&session.folder))
        }
    }
    let agents: Vec<Arc<dyn AgentProvider>> = vec![Arc::new(Missing), Arc::new(Fake(Vec::new()))];
    let mut panel = SessionsPanel::with_agents(agents);
    panel.root = Some(PathBuf::from("/p"));
    let Some(ToolPanelAction::Menu(rows)) = panel.header_action(CHOOSE) else {
        panic!("no chooser");
    };
    let looks: Vec<(String, ui_components::RowLook)> = rows
        .into_iter()
        .filter_map(|e| match e {
            ViewMenuEntry::Item { id, look, .. } => Some((id, look)),
            _ => None,
        })
        .collect();
    assert_eq!(looks.len(), 2);
    assert!(looks[0].1.disabled && !looks[0].1.checked, "not installed: greyed out");
    assert!(!looks[1].1.disabled && looks[1].1.checked, "the one \"+\" starts");
    assert!(!panel.menu_command(&format!("{NEW_WITH}missing")), "a greyed-out one never starts");
    assert!(matches!(panel.header_action(NEW), Some(ToolPanelAction::View(_))));
}

/// Pinned: on top of the list, above the favorites; unpinned, back in its place. Its
/// scrollbar hides at rest, as the project's tree's.
#[test]
fn a_pinned_session_comes_first() {
    let mut panel = listed(vec![session("a", 3), session("b", 2), session("c", 1)]);
    let project = panel.project.unwrap();
    crate::favorites::toggle((project, "fake", "b"), "session b");
    panel.filter();
    assert_eq!(panel.shown, [1, 0, 2], "the favorite first");
    let row = |n: f32| Point::new(50.0, n * ROW + 5.0);
    panel.menu_at(row(2.0)).unwrap();
    assert!(panel.menu_command(PIN));
    panel.filter();
    assert_eq!(panel.shown, [2, 1, 0], "pinned: above the favorite");
    let menu = panel.menu_at(row(0.0)).unwrap();
    assert!(menu.iter().any(|e| matches!(e, ViewMenuEntry::Item { id, label, .. }
        if id == PIN && *label == t("agents.unpin"))));
    assert!(panel.menu_command(PIN));
    panel.filter();
    assert_eq!(panel.shown, [1, 0, 2]);
    assert!(SessionsPanel::default().frame_deadline().is_none(), "at rest: no frames");
}

/// Folders group the list: a session moved into one is listed under it (set in), the
/// folder opened or closed by a click; a session dragged onto a folder goes into it, and
/// dragged out of it, out; a search shows a folder only with what's found in it.
#[test]
fn folders_group_the_sessions() {
    let mut panel = listed(vec![session("a", 3), session("b", 2), session("c", 1)]);
    let project = panel.project.unwrap();
    panel.row_h = ROW;
    let row = |n: f32| Point::new(50.0, n * ROW + 5.0);
    // "c" moved into a new folder from its menu: the folder named in its row.
    panel.menu_at(row(2.0)).unwrap();
    assert!(panel.menu_command(MOVE_NEW));
    assert!(panel.renaming.is_some(), "the new folder named in place");
    panel.text_input("Bugs");
    assert!(panel.edit_key_with(ViewerKey::Enter, KeyReach::default()));
    panel.shown_for = None;
    panel.filter();
    assert_eq!(panel.folders[0].name, "Bugs");
    assert_eq!(
        panel.rows,
        [
            Row::Folder(0),
            Row::Session { i: 2, nested: true },
            Row::Session { i: 0, nested: false },
            Row::Session { i: 1, nested: false },
        ]
    );
    assert_eq!(panel.folder_counts, [1]);
    // Closed by a click: its sessions hidden.
    assert!(panel.click(row(0.0)).is_none());
    panel.filter();
    assert_eq!(panel.rows.len(), 3);
    assert!(panel.click(row(0.0)).is_none());
    panel.filter();
    // "a" dragged onto the folder: into it, nothing opened.
    panel.click(row(2.0));
    assert!(panel.drag(row(1.0)));
    assert!(panel.drag(row(0.0)));
    assert_eq!(panel.drop_on, Some(DropOn::Folder(panel.folders[0].id.clone())));
    assert!(panel.release());
    assert!(panel.take_action().is_none(), "dragged: not opened");
    panel.filter();
    assert_eq!(panel.folder_counts, [2]);
    // Dropped on a session in the folder: it stays in it.
    panel.click(row(1.0));
    panel.drag(row(2.0));
    panel.release();
    panel.filter();
    assert_eq!(panel.folder_counts, [2]);
    // "c" dragged out of it, onto the loose rows.
    panel.click(row(1.0));
    panel.drag(row(3.0));
    panel.release();
    panel.filter();
    assert_eq!(panel.folder_counts, [1]);
    // A search: the folder only with what's found in it.
    panel.query.set_text("session b");
    panel.filter();
    assert!(!panel.rows.contains(&Row::Folder(0)), "nothing found in it: left out");
    // Deleted from its menu: its sessions back in the list.
    panel.query.set_text("");
    panel.filter();
    panel.menu_at(row(0.0)).unwrap();
    assert!(panel.menu_command(FOLDER_DELETE));
    panel.filter();
    assert!(panel.folders.is_empty() && panel.rows.len() == 3);
    assert!(crate::folders::list(project).is_empty());
}

/// Sessions of two agents: the filter beside the search is offered; choosing one lists only
/// its sessions (a folder holding none of them left out), "All agents" every one's again.
/// With one agent's sessions only, there's nothing to choose: no filter.
#[test]
fn the_list_is_filtered_by_agent() {
    #[derive(Debug)]
    struct Other;
    impl AgentProvider for Other {
        fn id(&self) -> &'static str {
            "other"
        }
        fn name(&self) -> String {
            "Other".into()
        }
        fn icon(&self) -> &'static str {
            "x"
        }
        fn detect(&self) -> Option<agents::AgentInstall> {
            None
        }
        fn sessions(&self, _root: &Path, _limit: usize) -> Vec<AgentSession> {
            Vec::new()
        }
        fn new_session(&self, root: &Path) -> agents::Launch {
            agents::Launch::new("other", &[], Some(root))
        }
        fn resume(&self, session: &AgentSession) -> agents::Launch {
            agents::Launch::new("other", &[], Some(&session.folder))
        }
    }
    let mut panel = listed(vec![session("a", 3), session("b", 2)]);
    panel.icons = vec![("fake", "sparkles"), ("other", "x")];
    assert!(!panel.filters_agents(), "one agent's sessions: nothing to choose");
    panel.agents = Some(vec![Arc::new(Fake(Vec::new())), Arc::new(Other)]);
    let mut theirs = session("c", 1);
    theirs.agent = "other";
    panel.sessions.push(theirs);
    panel.generation += 1;
    panel.filter();
    assert_eq!(panel.shown, [0, 1, 2]);
    assert!(panel.filters_agents());
    // Its list (the shared picker): every agent first, chosen; then each one's.
    panel.open_agent_filter();
    assert!(panel.filter_list.is_open());
    assert_eq!(panel.filter_rows, [None, Some("fake"), Some("other")]);
    assert!(panel.filter_list_event(Some(PickerEvent::Chosen(2))));
    panel.filter();
    assert_eq!(panel.shown, [2], "only the other agent's");
    assert_eq!(panel.agent_name("other"), "Other");
    panel.open_agent_filter();
    assert!(panel.filter_list_event(Some(PickerEvent::Chosen(0))));
    panel.filter();
    assert_eq!(panel.shown, [0, 1, 2], "every agent's again");
    // Open, it takes the keys (↓ then ↵ choose the first agent), never what's typed.
    panel.open_agent_filter();
    assert!(panel.takes_keys());
    assert!(!panel.text_input("x"), "nothing else has the keys");
    assert!(panel.edit_key_with(ViewerKey::Down, KeyReach::default()));
    assert!(panel.edit_key_with(ViewerKey::Enter, KeyReach::default()));
    panel.filter();
    assert_eq!(panel.shown, [0, 1], "only the first agent's");
    // A click anywhere while it's open is its own (outside: it closes).
    panel.open_agent_filter();
    assert!(panel.click(Point::new(5000.0, 5000.0)).is_none());
    assert!(!panel.filter_list.is_open());
}

/// The renamed row's field keeps what's typed and the edit commands under the agents' list
/// (its keys are the list's: Esc closes it, the name stays being typed); ⌘Z is always used.
#[test]
fn a_rename_under_the_agents_list() {
    let mut panel = listed(vec![session("a", 3)]);
    panel.start_rename(0);
    panel.open_agent_filter();
    assert!(panel.text_input("Matching"));
    assert!(ToolPanel::command(&mut panel, "select_all"));
    assert_eq!(panel.selected_text().as_deref(), Some("Matching"));
    assert!(panel.edit_key_with(ViewerKey::Escape, KeyReach::default()));
    assert!(!panel.filter_list.is_open() && panel.renaming.is_some(), "the list closed");
    assert!(ToolPanel::command(&mut panel, "redo"), "nothing to redo: still used");
    assert!(!ToolPanel::command(&mut panel, "paste"), "not one of its commands");
    assert!(!panel.edit_key_with(ViewerKey::Tab, KeyReach::default()), "Tab isn't the panel's");
}

/// Paints `panel` `w` × `h` at scale 1.
fn painted(panel: &mut SessionsPanel, w: f32, h: f32) {
    let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
    let (mut text, mut scene) = (text_layout::TextSystem::new(), render_api::Scene::default());
    panel.paint(ui_components::ViewerPaint {
        bounds: Rect::new((0.0, 0.0), (w, h)),
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
}

/// How far in from the panel's right edge its scrollbar's lane is pressed.
const LANE_INSET: f32 = 4.0;

/// A long list: its scrollbar, shown once scrolled, is pressed, dragged and let go (the
/// list follows), and wants a frame for its fade.
#[test]
fn the_list_scrolls_by_its_thumb() {
    let many = (0..200).map(|i| session(&format!("s{i}"), 200 - i)).collect();
    let mut panel = listed(many);
    let (w, h) = (300.0, 400.0);
    painted(&mut panel, w, h);
    assert!(panel.scroll(1.0), "it scrolls");
    painted(&mut panel, w, h);
    let lane = Point::new(w - LANE_INSET, panel.list.min_y() + 20.0);
    panel.hover(lane);
    assert!(panel.click(lane).is_none(), "the thumb takes the press");
    let before = panel.scroll;
    assert!(panel.drag(Point::new(lane.x, lane.y + 60.0)));
    assert!(panel.scroll > before, "the list followed");
    assert!(panel.release());
    painted(&mut panel, w, h);
    assert!(panel.frame_deadline().is_some(), "it fades out after a while");
}

/// The list's thumb dragged up over the search keeps the bar's cursor, never the field's
/// I-beam; let go, the field's again.
#[test]
fn the_thumb_dragged_over_the_search_keeps_its_cursor() {
    let many = (0..200).map(|i| session(&format!("s{i}"), 200 - i)).collect();
    let mut panel = listed(many);
    let (w, h) = (300.0, 400.0);
    painted(&mut panel, w, h);
    assert!(panel.scroll(1.0), "it scrolls");
    painted(&mut panel, w, h);
    let lane = Point::new(w - LANE_INSET, panel.list.min_y() + 20.0);
    panel.hover(lane);
    assert!(panel.click(lane).is_none(), "the thumb takes the press");
    let field = panel.field;
    let search = Point::new(field.min_x() + 30.0, field.min_y() + field.size.height / 2.0);
    panel.drag(search);
    assert_eq!(panel.cursor_at(search), Some(ui_components::scrollbar::CURSOR), "held");
    assert!(panel.release());
    panel.hover(search);
    assert_eq!(panel.cursor_at(search), Some(ViewerCursor::Text), "let go: the field's");
}

/// The agents' list open with its own search (many agents): what's typed goes to its
/// search, not to the panel's; the wheel is the list's.
#[test]
fn the_agents_list_takes_its_search_text_and_the_wheel() {
    use ui_components::control::Control;
    let mut list = ui_components::picker::Picker::default();
    let items = (0..40).map(|i| ui_components::picker::PickerItem {
        label: format!("agent {i}"),
        ..Default::default()
    });
    list.open(items.collect(), None);
    assert!(list.searches(), "enough agents for a search");
    let mut event = None;
    let mut part = parts::AgentsList { list: &mut list, event: &mut event };
    assert!(part.text("agent 3"), "typed into its search");
    assert!(part.takes_wheel(Point::new(0.0, 0.0)), "open: the wheel is its own");
    assert!(part.captures_keys());
    assert!(list.shown().len() < 40, "the search narrowed the agents");
}

/// A session whose tab is open says so on its row (as its terminal told it): awake, a dot and
/// "Open" (its memory once measured); asleep, the moon and how to wake it.
#[test]
fn a_session_s_row_says_whether_its_tab_is_open_or_asleep() {
    use contracts::sleep::{CanSleep, SleepState as TerminalState};
    let id = format!("open-{:x}", kernel::id::new_uuid());
    let key = format!("open-key-{:x}", kernel::id::new_uuid());
    let mut panel = listed(vec![session(&id, 100)]);
    crate::follow::follow(
        (key.clone(), crate::follow::Agent(Arc::new(Fake(Vec::new()))), Some(id)),
        (PathBuf::from("/p"), "Work".into()),
    );
    let open = TerminalState {
        kind: "fake",
        memory: None,
        running: true,
        asleep: false,
        can_sleep: CanSleep::Yes,
    };
    crate::follow::told(kernel::ProjectId::new(), &key, Some(open));
    painted(&mut panel, 300.0, 400.0);
    let (held, _) = *panel.holds.first().expect("its row tells it");
    let at = Point::new(held.min_x() + 1.0, held.min_y() + held.size.height / 2.0);
    assert_eq!(panel.tooltip_at(at).map(|t| t.label), Some(t("agents.open")));
    let asleep = TerminalState { asleep: true, running: false, ..open };
    crate::follow::told(kernel::ProjectId::new(), &key, Some(asleep));
    painted(&mut panel, 300.0, 400.0);
    let (held, _) = *panel.holds.first().unwrap();
    let at = Point::new(held.min_x() + 1.0, held.min_y() + held.size.height / 2.0);
    assert_eq!(panel.tooltip_at(at).map(|t| t.label), Some(t("agents.asleep")));
    crate::follow::forget(&key);
}

/// The dot says its program runs, whatever it can do: one that can't be resumed (nobody
/// says how) still runs, and shows it; one ended shows nothing.
#[test]
fn the_open_dot_follows_whether_its_program_runs() {
    use contracts::sleep::{CanSleep, SleepState as TerminalState};
    let id = format!("runs-{:x}", kernel::id::new_uuid());
    let key = format!("runs-key-{:x}", kernel::id::new_uuid());
    let mut panel = listed(vec![session(&id, 100)]);
    crate::follow::follow(
        (key.clone(), crate::follow::Agent(Arc::new(Fake(Vec::new()))), Some(id)),
        (PathBuf::from("/p"), "Work".into()),
    );
    let runs = TerminalState {
        kind: "fake",
        memory: None,
        running: true,
        asleep: false,
        can_sleep: CanSleep::No,
    };
    crate::follow::told(kernel::ProjectId::new(), &key, Some(runs));
    painted(&mut panel, 300.0, 400.0);
    assert!(!panel.holds.is_empty(), "running, though it can't sleep: its dot");
    let ended = TerminalState { running: false, ..runs };
    crate::follow::told(kernel::ProjectId::new(), &key, Some(ended));
    painted(&mut panel, 300.0, 400.0);
    assert!(panel.holds.is_empty(), "ended: nothing");
    crate::follow::forget(&key);
}
