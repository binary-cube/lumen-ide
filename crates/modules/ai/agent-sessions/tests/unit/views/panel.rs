use super::keys::RowId;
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
    let row = at(&mut panel, 0);
    assert!(panel.click(row).is_none(), "opened on letting go");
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
    let row = at(&mut panel, 0);
    panel.click(row);
    panel.release();
    let text = asked(panel.take_action());
    assert!(text.starts_with("RunInTerminal") && text.contains("--resume"), "{text}");
    let menu = panel.menu_at(row).unwrap();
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
    rows_drawn(&mut panel);
    assert_eq!(panel.missing.len(), 1, "the one gone, first");
    assert_eq!(panel.shown, [2, 0, 1], "the favorite first, then the rest");
    // Row 0: the missing one (no session); row 1: "c".
    assert_eq!(
        {
            let p = at(&mut panel, 0);
            panel.row_at(p)
        },
        None
    );
    assert_eq!(
        {
            let p = at(&mut panel, 0);
            panel.missing_at(p)
        },
        Some(0)
    );
    assert_eq!(
        {
            let p = at(&mut panel, 1);
            panel.row_at(p)
        },
        Some(2)
    );
    // Its menu takes "a" in.
    assert!(
        {
            let p = at(&mut panel, 2);
            panel.menu_at(p)
        }
        .is_some()
    );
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
    panel.pointer.row = panel.row_id(0);
    let clear = Point::new(field.max_x() - 17.0, field.min_y() + field.size.height / 2.0);
    assert_eq!(panel.cursor_at(clear), Some(ViewerCursor::Pointer), "× is a hand");
    assert!(panel.click(clear).is_none());
    assert_eq!(panel.query.text(), "");
    assert_eq!(panel.pointer.row, None, "searched again");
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
    rows_drawn(&mut panel);
    // The stars as the rows were drawn: one per row, in one column.
    let on = |panel: &mut SessionsPanel, n| {
        rows_drawn(panel);
        decoration(panel, (n, rows::STAR)).center()
    };
    let star = on(&mut panel, 1);
    assert_eq!(star.x, on(&mut panel, 0).x, "in one column");
    assert_eq!(panel.tooltip_at(star).map(|t| t.label), Some(t("agents.favorite")));
    assert!(panel.click(star).is_none(), "nothing opened");
    assert!(!panel.release() || panel.take_action().is_none());
    panel.filter();
    assert_eq!(panel.shown, [1, 0], "now a favorite: first");
    // Only the favorites.
    assert!(panel.header_action(ONLY_FAVORITES).is_none());
    panel.filter();
    assert_eq!(panel.shown, [1]);
    assert!(panel.header().unwrap().iter().any(|b| b.icon == crate::FAVORITE_ON_ICON));
    let star = on(&mut panel, 0);
    assert_eq!(panel.tooltip_at(star).map(|t| t.label), Some(t("agents.unfavorite")));
    assert!(panel.click(star).is_none());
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
    rows_drawn(&mut panel);
    panel
}

/// Row `n` drawn again where it is now: a point on its label.
pub(super) fn at(panel: &mut SessionsPanel, n: usize) -> Point {
    rows_drawn(panel);
    let drawn = panel.tree.0.list().drawn().iter();
    let (rect, _) = drawn.into_iter().find(|(_, m)| *m == n).expect("drawn");
    Point::new(rect.min_x() + 80.0, rect.center().y)
}

/// Where row `n`'s decoration `k` was drawn last.
fn decoration(panel: &SessionsPanel, (n, k): (usize, usize)) -> Rect {
    let drawn = panel.tree.0.list().decorations_drawn().iter();
    drawn.into_iter().find(|(_, m, j)| (*m, *j) == (n, k)).map(|(r, ..)| *r).expect("drawn")
}

/// The rows drawn in the panel's list as it is (where a row is, under the mouse, is where
/// it was drawn).
pub(super) fn rows_drawn(panel: &mut SessionsPanel) {
    panel.filter();
    let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
    let (mut text, mut scene) = (text_layout::TextSystem::new(), render_api::Scene::default());
    let ds = ui_components::ds::Ctx::new(&palette, 1.0);
    let mut ctx = ui_components::ViewerPaint {
        bounds: panel.list,
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    };
    panel.paint_rows(&mut ctx, &ds);
}

/// The row under the mouse shows its "⋮" (in its age's place): a click opens its menu under
/// it, without opening the session; it says what it is.
#[test]
fn a_row_s_more_button_opens_its_menu() {
    let mut panel = listed(vec![session("a", 3)]);
    let row = at(&mut panel, 0);
    assert!(panel.hover(row), "its row under the mouse");
    rows_drawn(&mut panel);
    let button = decoration(&panel, (0, rows::AGE));
    let on = button.center();
    assert!(panel.hover(on) && panel.pointer.more);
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

/// The mouse going straight from a row onto another's "⋮" lights it at once (the hover knows
/// the row it's on before the row is drawn hovered).
#[test]
fn the_more_button_lights_on_the_first_move() {
    let mut panel = listed(vec![session("a", 3), session("b", 2)]);
    let row = at(&mut panel, 0);
    assert!(panel.hover(row));
    rows_drawn(&mut panel);
    let age = decoration(&panel, (1, rows::AGE)).center();
    assert!(panel.hover(age));
    assert!(panel.pointer.more, "lit on the first move");
}

/// Marked done: after the others, dimmed; unread: cleared once it's opened; a color label
/// chosen, then back to none — each kept for the project.
#[test]
fn a_session_is_marked_from_its_menu() {
    let mut panel = listed(vec![session("a", 3), session("b", 2)]);
    let project = panel.project.unwrap();
    {
        let p = at(&mut panel, 0);
        panel.menu_at(p)
    }
    .unwrap();
    assert!(panel.menu_command(DONE));
    panel.filter();
    assert_eq!(panel.shown, [1, 0], "done: after the others");
    {
        let p = at(&mut panel, 1);
        panel.menu_at(p)
    }
    .unwrap();
    assert!(panel.menu_command(&format!("{LABEL}green")));
    {
        let p = at(&mut panel, 1);
        panel.menu_at(p)
    }
    .unwrap();
    assert!(panel.menu_command(UNREAD));
    panel.filter();
    let mark = panel.marked[0].clone().unwrap();
    assert!(mark.done && mark.unread && mark.label == Some(Label::Green));
    // Its menu says how it stands: the label checked, "not done", "read".
    let menu = {
        let p = at(&mut panel, 1);
        panel.menu_at(p)
    }
    .unwrap();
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
    {
        let p = at(&mut panel, 1);
        panel.menu_at(p)
    }
    .unwrap();
    assert!(panel.menu_command(LABEL));
    {
        let p = at(&mut panel, 1);
        panel.menu_at(p)
    }
    .unwrap();
    assert!(panel.menu_command(DONE));
    panel.filter();
    assert!(crate::favorites::marks(project).is_empty(), "nothing marked: not kept");
}

/// An agent that can't rename its sessions: its menu's "Rename" greyed out. One that can:
/// the title typed in the row, ↵ gives it (shown at once); Esc leaves it as it was.
#[test]
fn a_session_is_renamed_in_its_row() {
    let mut panel = listed(vec![session("a", 3)]);
    let row = at(&mut panel, 0);
    let menu = panel.menu_at(row).unwrap();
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
    {
        let p = at(&mut panel, 2);
        panel.menu_at(p)
    }
    .unwrap();
    assert!(panel.menu_command(PIN));
    panel.filter();
    assert_eq!(panel.shown, [2, 1, 0], "pinned: above the favorite");
    let menu = {
        let p = at(&mut panel, 0);
        panel.menu_at(p)
    }
    .unwrap();
    assert!(menu.iter().any(|e| matches!(e, ViewMenuEntry::Item { id, label, .. }
        if id == PIN && *label == t("agents.unpin"))));
    assert!(panel.menu_command(PIN));
    panel.filter();
    assert_eq!(panel.shown, [1, 0, 2]);
    assert!(!SessionsPanel::default().frames().loading, "at rest: no frames");
}

/// Folders group the list: a session moved into one is listed under it (set in), the
/// folder opened or closed by a click; a session dragged onto a folder goes into it, and
/// dragged out of it, out; a search shows a folder only with what's found in it.
#[test]
fn folders_group_the_sessions() {
    // Folds at their end at once: where a row is (dragged to, from) never depends on how
    // long a step took.
    kernel::anim::still_on_this_thread(true);
    let mut panel = listed(vec![session("a", 3), session("b", 2), session("c", 1)]);
    let project = panel.project.unwrap();
    // "c" moved into a new folder from its menu: the folder named in its row.
    {
        let p = at(&mut panel, 2);
        panel.menu_at(p)
    }
    .unwrap();
    assert!(panel.menu_command(MOVE_NEW));
    assert!(panel.renaming.is_some(), "the new folder named in place");
    rows_drawn(&mut panel);
    assert!(panel.tree.0.list().editing_at().is_some(), "its field in its row");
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
    assert!(
        {
            let p = at(&mut panel, 0);
            panel.click(p)
        }
        .is_none()
    );
    assert!(panel.release());
    panel.filter();
    assert_eq!(panel.rows.len(), 3);
    assert!(
        {
            let p = at(&mut panel, 0);
            panel.click(p)
        }
        .is_none()
    );
    assert!(panel.release());
    panel.filter();
    // "a" dragged onto the folder: into it, nothing opened.
    {
        let p = at(&mut panel, 2);
        panel.click(p)
    };
    assert!({
        let p = at(&mut panel, 1);
        panel.drag(p)
    });
    assert!({
        let p = at(&mut panel, 0);
        panel.drag(p)
    });
    let folder = RowId::Folder(panel.folders[0].id.clone());
    assert_eq!(panel.tree.0.list().drop_target(), Some(&folder));
    assert!(panel.release());
    assert!(panel.take_action().is_none(), "dragged: not opened");
    panel.filter();
    assert_eq!(panel.folder_counts, [2]);
    // Dropped on a session in the folder: it stays in it.
    {
        let p = at(&mut panel, 1);
        panel.click(p)
    };
    {
        let p = at(&mut panel, 2);
        panel.drag(p)
    };
    panel.release();
    panel.filter();
    assert_eq!(panel.folder_counts, [2]);
    // "c" dragged out of it, onto the loose rows.
    {
        let p = at(&mut panel, 1);
        panel.click(p)
    };
    {
        let p = at(&mut panel, 3);
        panel.drag(p)
    };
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
    {
        let p = at(&mut panel, 0);
        panel.menu_at(p)
    }
    .unwrap();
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
/// Draws it; what its parts wished while drawn (the frames they ask for themselves).
fn painted(panel: &mut SessionsPanel, w: f32, h: f32) -> render_api::FrameWish {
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
    scene.frame_wish()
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
    let before = panel.tree.0.list().offset();
    assert!(panel.drag(Point::new(lane.x, lane.y + 60.0)));
    assert!(panel.tree.0.list().offset() > before, "the list followed");
    assert!(panel.release());
    let wish = painted(&mut panel, w, h);
    assert!(wish.due().is_some(), "its bar asks to fade out after a while");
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
    rows_drawn(&mut panel);
    let dot = decoration(&panel, (0, rows::RUNNING)).center();
    assert_eq!(panel.tooltip_at(dot).map(|t| t.label), Some(t("agents.open")));
    let asleep = TerminalState { asleep: true, running: false, ..open };
    crate::follow::told(kernel::ProjectId::new(), &key, Some(asleep));
    rows_drawn(&mut panel);
    let moon = decoration(&panel, (0, rows::HELD)).center();
    assert_eq!(panel.tooltip_at(moon).map(|t| t.label), Some(t("agents.asleep")));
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
    rows_drawn(&mut panel);
    let held = |panel: &SessionsPanel| {
        let drawn = panel.tree.0.list().decorations_drawn().iter();
        drawn.into_iter().any(|(_, _, k)| *k == rows::HELD || *k == rows::RUNNING)
    };
    assert!(held(&panel), "running, though it can't sleep: its dot");
    let ended = TerminalState { running: false, ..runs };
    crate::follow::told(kernel::ProjectId::new(), &key, Some(ended));
    rows_drawn(&mut panel);
    assert!(!held(&panel), "ended: nothing");
    crate::follow::forget(&key);
}

/// More to read: "Show more…" after the last row, clicked or ↵, reads more; a session's
/// marks show on its row (unread: a dot before its icon; a color label: its row tinted).
#[test]
fn show_more_reads_more_and_marks_show_on_the_row() {
    let mut panel = listed(vec![session("a", 3), session("b", 2)]);
    panel.more = true;
    panel.shown_for = None;
    rows_drawn(&mut panel);
    assert_eq!(panel.rows.last(), Some(&Row::More));
    let before = panel.limit;
    let more = at(&mut panel, 2);
    assert!(panel.click(more).is_none());
    assert!(panel.release());
    assert_eq!(panel.limit, before + MORE, "more asked for");
    // A search looks through them all: no "Show more…".
    panel.query.set_text("session");
    panel.filter();
    assert!(!panel.rows.contains(&Row::More));
    panel.query.set_text("");
    let project = panel.project.unwrap();
    crate::favorites::mark((project, "fake", "a"), |m| {
        m.unread = true;
        m.label = Some(Label::Green);
    });
    panel.shown_for = None;
    panel.filter();
    let marks = rows::Painted::default();
    let source = rows::source!(panel, marks);
    let row = ui_components::list_view::ListSource::row(&source, 0);
    assert!(!row.muted && row.tint.is_none(), "nothing drawn without a paint");
    let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
    let look = ui_components::list_view::RowLook { icons: &icons, palette: &palette };
    let source = rows::source!(panel, rows::Painted { look: Some(look), ..marks });
    let row = ui_components::list_view::ListSource::row(&source, 0);
    assert!(row.lead.is_some(), "unread: a dot before its icon");
    assert!(row.tint.is_some(), "its color label: its row tinted");
}

/// Only the rows in view (and a few past them) ask what their terminals hold: each ask takes
/// the follower's lock, so a long list scrolled asks for what it shows.
#[test]
fn only_the_rows_in_view_ask_their_terminals() {
    let many = (0..200).map(|n| session(&format!("s{n}"), 1000 - n)).collect();
    let mut panel = listed(many);
    panel.limit = 200;
    rows_drawn(&mut panel);
    assert!(panel.rows.len() >= 200, "{}", panel.rows.len());
    assert!(panel.held.len() < 60, "asked for {} rows", panel.held.len());
    assert_eq!(panel.held_from, 0);
    panel.tree.0.list_mut().scroll_to(100.0 * rows::ROW);
    rows_drawn(&mut panel);
    assert!(panel.held_from > 50, "follows the scroll: from {}", panel.held_from);
    assert!(panel.held.len() < 60);
    assert!(panel.held_at(0).is_none(), "out of view: not asked");
}
