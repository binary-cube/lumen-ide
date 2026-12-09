use std::path::Path;

use super::*;
use crate::palette::Palette;
use render_api::Scene;

fn project(path: &str) -> RecentProject {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned());
    RecentProject {
        name: name.unwrap_or_default(),
        display: path.to_owned(),
        path: PathBuf::from(path),
        kind: None,
    }
}

/// `/w/a` in group "Clients" › "Inner", `/w/b` and `/w/d` in "Clients", `/w/c` in the
/// recent group.
fn sample() -> (RecentList, GroupId, GroupId) {
    let paths = ["/w/a", "/w/b", "/w/c", "/w/d"];
    let mut model = RecentProjects::of(paths.iter().map(PathBuf::from).collect());
    let clients = model.new_group("Clients", None);
    let inner = model.new_group("Inner", Some(clients));
    model.move_to(Path::new("/w/a"), inner, Place::Anywhere);
    model.move_to(Path::new("/w/b"), clients, Place::Anywhere);
    model.move_to(Path::new("/w/d"), clients, Place::Anywhere);
    let projects = paths.iter().map(|p| project(p)).collect();
    (RecentList { model, projects, sessions: Vec::new() }, clients, inner)
}

/// The list as the empty screen shows it, tall enough for every row.
fn paint(picker: &mut ProjectsPicker, recent: &RecentList) {
    paint_in(picker, recent, 2000.0);
}

/// The list as the empty screen shows it, `height` tall.
/// Draws it; what it wished while drawn (its list asks for its own frames).
fn paint_in(
    picker: &mut ProjectsPicker,
    recent: &RecentList,
    height: f32,
) -> render_api::FrameWish {
    let palette = Palette::dark();
    let ctx = Ctx::new(&palette, 1.0);
    let mut scene = Scene::default();
    let painter = Painter {
        text: &mut text_layout::TextSystem::new(),
        scene: &mut scene,
        palette: &palette,
        icons: &icons::Icons::builtin(),
    };
    picker.rebuild(None, recent);
    picker.paint_content(Rect::new((0.0, 0.0), (800.0, height)), painter, &ctx);
    scene.frame_wish()
}

/// The list painted as made last (the caller listed it), tall enough for every row.
fn paint_listed(picker: &mut ProjectsPicker) {
    let palette = Palette::dark();
    let ctx = Ctx::new(&palette, 1.0);
    let painter = Painter {
        text: &mut text_layout::TextSystem::new(),
        scene: &mut Scene::default(),
        palette: &palette,
        icons: &icons::Icons::builtin(),
    };
    picker.paint_content(Rect::new((0.0, 0.0), (800.0, 2000.0)), painter, &ctx);
}

/// The list painted until its rows stop moving (a fold slides), then once more: a slide
/// may end between a frame and the question, that frame drawn halfway.
fn settle(picker: &mut ProjectsPicker, recent: &RecentList) {
    kernel::eventually::surely("the rows settle", std::time::Duration::from_secs(2), || {
        paint(picker, recent);
        !picker.moving()
    });
    paint(picker, recent);
}

/// A point at `part` of row `r`'s height.
fn at(r: Rect, part: f32) -> Point {
    Point::new(r.min_x() + r.size.width / 2.0, r.min_y() + r.size.height * part)
}

/// Drags the row of `from` to `to` and drops it.
fn drop_on(picker: &mut ProjectsPicker, from: &str, to: Point) -> Option<PickerAction> {
    picker.hit(center(row_of(picker, from)));
    picker.drag(to);
    picker.release()
}

fn moved(path: &str, into: GroupId, place: Place) -> Option<PickerAction> {
    Some(PickerAction::MoveProject { path: PathBuf::from(path), into, place })
}

/// The history's rows, as (depth, name), groups marked with `+` / `-`.
fn tree(picker: &ProjectsPicker) -> Vec<(usize, String)> {
    picker
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Group { name, depth, collapsed, .. } => {
                Some((*depth, format!("{}{name}", if *collapsed { "+" } else { "-" })))
            }
            Item::Project { project, depth, .. } => Some((*depth, project.name.clone())),
            _ => None,
        })
        .collect()
}

fn row_of(picker: &ProjectsPicker, name: &str) -> Rect {
    let at = picker.items.iter().position(|i| match i {
        Item::Group { name: n, .. } => group_name(n) == name,
        Item::Project { project, .. } => project.name == name,
        _ => false,
    });
    at.and_then(|i| rect_of(picker, i)).unwrap_or_else(|| panic!("no row for {name}"))
}

/// Where item `i`'s row was drawn.
fn rect_of(picker: &ProjectsPicker, i: usize) -> Option<Rect> {
    let key = picker.listed.key(i)?;
    let source = picker.rows(None);
    let drawn = picker.tree.0.list().drawn().iter().map(|(r, _)| *r);
    drawn.into_iter().find(|r| picker.tree.0.key_at(r.center(), &source).as_ref() == Some(key))
}

/// The first item `is` says, its row as drawn.
fn row_where(picker: &ProjectsPicker, is: fn(&Item) -> bool) -> Rect {
    let i = picker.items.iter().position(is).expect("no such item");
    rect_of(picker, i).expect("not drawn")
}

/// The button drawn on the first row whose item `is` says.
fn button_on(picker: &ProjectsPicker, is: fn(&Item) -> bool) -> Rect {
    let i = picker.items.iter().position(is).expect("no such item");
    let key = picker.listed.key(i).cloned();
    let drawn = picker.tree.0.list().decorations_drawn().iter();
    let found = drawn.into_iter().find(|(_, n, _)| picker.key_shown(*n) == key);
    found.map(|(r, ..)| *r).expect("no button")
}

/// The row of the first item `is` says chosen (not by the keys).
fn choose(picker: &mut ProjectsPicker, is: fn(&Item) -> bool) {
    let i = picker.items.iter().position(is).expect("no such item");
    let key = picker.listed.key(i).cloned().expect("listed");
    picker.tree.0.list_mut().choose(key);
    picker.title_keyed = false;
}

fn center(r: Rect) -> Point {
    Point::new(r.min_x() + r.size.width / 2.0, r.min_y() + r.size.height / 2.0)
}

#[test]
fn groups_show_nested_with_the_recent_one() {
    let (mut recent, clients, _) = sample();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    let open = format!("-{}", i18n::t("home.recent_group"));
    let expected = [
        (0, open.as_str()),
        (1, "c"),
        (0, "-Clients"),
        (1, "-Inner"),
        (2, "a"),
        (1, "b"),
        (1, "d"),
    ];
    let expected: Vec<_> = expected.iter().map(|(d, n)| (*d, (*n).to_owned())).collect();
    assert_eq!(tree(&picker), expected);
    // Collapsed: what it holds is hidden; it still counts it.
    recent.model.set_collapsed(clients, true);
    paint(&mut picker, &recent);
    assert_eq!(tree(&picker)[2..], [(0, "+Clients".to_owned())]);
    let count = picker.items.iter().find_map(|i| match i {
        Item::Group { id, count, .. } if *id == clients => Some(*count),
        _ => None,
    });
    assert_eq!(count, Some(3));
}

#[test]
fn a_click_on_a_group_toggles_it_on_release() {
    let (recent, clients, _) = sample();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    let point = center(row_of(&picker, "Clients"));
    assert_eq!(picker.hit(point), None, "a press waits for the release");
    assert!(picker.pressed());
    assert_eq!(picker.release(), Some(PickerAction::ToggleGroup(clients)));
    assert!(!picker.pressed());
    assert_eq!(picker.selected_group(), Some((clients, false)));
}

#[test]
fn dragging_a_project_into_a_group_or_between_two() {
    let (recent, clients, inner) = sample();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    // Onto a group's row: into it, where its order puts it.
    let to = center(row_of(&picker, "Inner"));
    assert_eq!(drop_on(&mut picker, "c", to), moved("/w/c", inner, Place::Anywhere));
    // Onto the history's title: the recent group.
    let to = center(row_where(&picker, |i| matches!(i, Item::HistoryHeader(_))));
    assert_eq!(drop_on(&mut picker, "a", to), moved("/w/a", RECENT, Place::Anywhere));
    // The upper half of a project: before it; the lower half: before the next one, or at
    // the end.
    let b = row_of(&picker, "b");
    let before_b = Place::Before(PathBuf::from("/w/b"));
    assert_eq!(drop_on(&mut picker, "c", at(b, 0.3)), moved("/w/c", clients, before_b));
    let before_d = Place::Before(PathBuf::from("/w/d"));
    assert_eq!(drop_on(&mut picker, "c", at(b, 0.7)), moved("/w/c", clients, before_d));
    let d = row_of(&picker, "d");
    assert_eq!(drop_on(&mut picker, "c", at(d, 0.7)), moved("/w/c", clients, Place::End));
    // Onto itself: nowhere.
    assert_eq!(drop_on(&mut picker, "b", at(b, 0.7)), None, "onto itself");
    // Onto a project of the recent group: just into it (always by opening).
    let c = row_of(&picker, "c");
    assert_eq!(drop_on(&mut picker, "a", at(c, 0.3)), moved("/w/a", RECENT, Place::Anywhere));
}

#[test]
fn dragging_a_group_before_after_or_into_another() {
    let (recent, clients, inner) = sample();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    let row = row_of(&picker, "Clients");
    let group = |id, parent, before| Some(PickerAction::MoveGroup { id, parent, before });
    // Its top quarter: before it, as a sibling.
    assert_eq!(drop_on(&mut picker, "Inner", at(row, 0.1)), group(inner, None, Some(clients)));
    // Its middle: into it (an expanded one's bottom too).
    let recent_row = row_of(&picker, &i18n::t("home.recent_group"));
    assert_eq!(drop_on(&mut picker, "Inner", at(row, 0.9)), group(inner, Some(clients), None));
    // Never into itself or its subgroups.
    let inner_row = row_of(&picker, "Inner");
    assert_eq!(drop_on(&mut picker, "Clients", center(inner_row)), None);
    // The recent group takes no subgroups: below its top quarter, after it.
    assert_eq!(
        drop_on(&mut picker, "Inner", center(recent_row)),
        group(inner, None, Some(clients))
    );
    // The recent group itself moves.
    assert_eq!(
        drop_on(&mut picker, &i18n::t("home.recent_group"), at(row, 0.5)),
        group(RECENT, Some(clients), None)
    );
}

#[test]
fn a_drag_near_an_edge_scrolls_the_list() {
    let paths: Vec<String> = (0..20).map(|i| format!("/w/p{i}")).collect();
    let model = RecentProjects::of(paths.iter().map(PathBuf::from).collect());
    let projects = paths.iter().map(|p| project(p)).collect();
    let recent = RecentList { model, projects, sessions: Vec::new() };
    let mut picker = ProjectsPicker::default();
    paint_in(&mut picker, &recent, 400.0);
    assert!(!picker.moving());
    picker.hit(center(row_of(&picker, "p0")));
    let bottom = Point::new(200.0, picker.list.max_y() - 4.0);
    picker.drag(bottom);
    // Held at the bottom edge it keeps scrolling: its list asks for the frames it scrolls in.
    let asks_now = |wish: &render_api::FrameWish| {
        wish.wished().any(|(by, at)| by == "list" && at <= kernel::time::now())
    };
    assert!(asks_now(&paint_in(&mut picker, &recent, 400.0)), "it scrolls by itself");
    std::thread::sleep(std::time::Duration::from_millis(30));
    paint_in(&mut picker, &recent, 400.0);
    assert!(picker.tree.0.list().offset() > 0.0);
    // Away from the edges, it stops.
    picker.drag(Point::new(200.0, picker.list.min_y() + picker.list.size.height / 2.0));
    assert!(!asks_now(&paint_in(&mut picker, &recent, 400.0)), "it stops");
    picker.release();
}

#[test]
fn filtering_shows_a_flat_list_with_the_group_path() {
    let (recent, _, _) = sample();
    let mut picker = ProjectsPicker::default();
    picker.type_text("inner");
    paint(&mut picker, &recent);
    let found: Vec<_> = picker
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Project { project, depth, place, .. } => {
                Some((project.name.clone(), *depth, place.clone()))
            }
            Item::Group { .. } => panic!("no groups while filtering"),
            _ => None,
        })
        .collect();
    assert_eq!(found, vec![("a".to_owned(), 0, Some("Clients / Inner".to_owned()))]);
}

#[test]
fn right_click_targets() {
    let (recent, clients, _) = sample();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    let target = picker.target_at(center(row_of(&picker, "Clients")));
    assert_eq!(target, Some(PickerTarget::Group(clients)));
    assert_eq!(
        picker.target_at(center(row_of(&picker, "b"))),
        Some(PickerTarget::Project { path: PathBuf::from("/w/b"), current: false })
    );
    let title = row_where(&picker, |i| matches!(i, Item::HistoryHeader(_)));
    let corner = Point::new(title.min_x() + 4.0, title.max_y() - 4.0);
    assert_eq!(picker.target_at(corner), Some(PickerTarget::History));
    let button = button_on(&picker, |i| matches!(i, Item::HistoryHeader(_)));
    assert_eq!(picker.hit(center(button)), Some(PickerAction::NewGroup));
}

/// The top bar's list offers closing the window's project, only while one is open.
#[test]
fn the_list_closes_the_current_project_only_when_there_is_one() {
    let (recent, ..) = sample();
    let closes = |picker: &ProjectsPicker| {
        picker
            .items
            .iter()
            .any(|i| matches!(i, Item::Action { action: PickerAction::CloseProject, .. }))
    };
    let mut picker = ProjectsPicker::default();
    picker.rebuild(None, &recent);
    assert!(!closes(&picker));
    picker.rebuild(Some(&project("/w/c")), &recent);
    assert!(closes(&picker));
}

/// The current project's kind offers its settings (a remote project's connection) as an
/// action of the list; a local project offers none.
#[test]
fn the_current_project_s_kind_offers_its_settings() {
    let (recent, ..) = sample();
    let edits = |picker: &ProjectsPicker| {
        picker.items.iter().find_map(|i| match i {
            Item::Action { label, action: PickerAction::EditProject(path), .. } => {
                Some((label.clone(), path.clone()))
            }
            _ => None,
        })
    };
    let mut picker = ProjectsPicker::default();
    picker.rebuild(Some(&project("/w/c")), &recent);
    assert_eq!(edits(&picker), None, "a local project");
    let mut remote = project("/w/c");
    remote.kind = Some(workbench_model::ProjectKind {
        icon: "refresh",
        label: "FTP".into(),
        detail: None,
        edit: Some(workbench_model::ProjectEdit {
            label: "Remote Connection…".into(),
            menu_label: "Edit Connection…".into(),
            icon: "gear",
        }),
    });
    picker.rebuild(Some(&remote), &recent);
    assert_eq!(edits(&picker), Some(("Remote Connection…".into(), PathBuf::from("/w/c"))));
}

fn sample_sessions() -> Vec<HomeSession> {
    let file = |path: &str| HomeFile {
        name: Path::new(path).file_name().unwrap().to_string_lossy().into_owned(),
        detail: String::new(),
        path: PathBuf::from(path),
        icon: None,
    };
    let window = |name: &str, project: bool, files: &[&str]| HomeSessionWindow {
        name: name.to_owned(),
        detail: String::new(),
        project,
        path: project.then(|| PathBuf::from("/w").join(name)),
        files: files.iter().map(|f| file(f)).collect(),
    };
    vec![
        HomeSession {
            id: 1,
            when: "2 hours ago".into(),
            crashed: true,
            windows: vec![window("shop", true, &["/w/shop/a.php"]), window("alone", false, &[])],
        },
        HomeSession { id: 2, when: "2 days ago".into(), crashed: false, windows: Vec::new() },
    ]
}

#[test]
fn past_sessions_show_as_a_collapsed_tree_that_expands_and_reopens() {
    let (mut recent, ..) = sample();
    recent.sessions = sample_sessions();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    let sessions = || {
        |i: &Item| {
            matches!(i, Item::Session { .. } | Item::SessionWindow { .. } | Item::SessionFile(_))
        }
    };
    assert_eq!(picker.items.iter().filter(|i| sessions()(i)).count(), 2, "collapsed at first");
    // A click on the session's row expands it (its windows below).
    let row = row_where(&picker, |i| matches!(i, Item::Session { id: 1, .. }));
    let action = picker.hit(center(row)).expect("a session's row");
    assert_eq!(action, PickerAction::ToggleSession(1));
    assert!(action.keeps_open() && picker.toggle_fold(&action));
    settle(&mut picker, &recent);
    let windows: Vec<&Item> =
        picker.items.iter().filter(|i| matches!(i, Item::SessionWindow { .. })).collect();
    assert_eq!(windows.len(), 2);
    // A window with files expands to them; one without has nothing to expand.
    let alone =
        picker.items.iter().find(|i| matches!(i, Item::SessionWindow { index: 1, .. })).unwrap();
    assert_eq!(alone.action(), None);
    // A project's window: its row opens the project, its chevron shows its files.
    let shop = row_where(&picker, |i| matches!(i, Item::SessionWindow { index: 0, .. }));
    assert_eq!(picker.hit(center(shop)), Some(PickerAction::OpenRecent(PathBuf::from("/w/shop"))));
    // Its chevron: past the list's padding, one level in.
    let chevron = Point::new(shop.min_x() + 14.0 + 28.0 + 6.0, center(shop).y);
    let action = picker.hit(chevron).expect("its chevron");
    assert_eq!(action, PickerAction::ToggleSessionWindow(1, 0));
    assert!(picker.toggle_fold(&action));
    settle(&mut picker, &recent);
    let file = picker.items.iter().find(|i| matches!(i, Item::SessionFile(_))).unwrap();
    assert_eq!(file.action(), Some(PickerAction::OpenPath(PathBuf::from("/w/shop/a.php"))));
    // Its "Reopen" button.
    let button = button_on(&picker, |i| matches!(i, Item::Session { id: 1, .. }));
    assert_eq!(picker.hit(center(button)), Some(PickerAction::RestoreSession(1)));
    assert!(!PickerAction::RestoreSession(1).keeps_open());
}

#[test]
fn past_sessions_are_not_listed_while_filtering() {
    let (mut recent, ..) = sample();
    recent.sessions = sample_sessions();
    let mut picker = ProjectsPicker::default();
    picker.type_text("w");
    paint(&mut picker, &recent);
    assert!(!picker.items.iter().any(|i| matches!(i, Item::Session { .. })));
}

#[test]
fn arrows_fold_a_past_session_and_its_windows() {
    let (mut recent, ..) = sample();
    recent.sessions = sample_sessions();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    choose(&mut picker, |i| matches!(i, Item::Session { id: 1, .. }));
    assert!(picker.fold_selected_session(false), "→ expands");
    paint(&mut picker, &recent);
    assert!(picker.items.iter().any(|i| matches!(i, Item::SessionWindow { .. })));
    assert!(picker.fold_selected_session(false), "→ again: stays expanded");
    paint(&mut picker, &recent);
    assert!(picker.items.iter().any(|i| matches!(i, Item::SessionWindow { .. })));
    choose(&mut picker, |i| matches!(i, Item::SessionWindow { index: 0, .. }));
    assert!(picker.fold_selected_session(false));
    paint(&mut picker, &recent);
    assert!(picker.items.iter().any(|i| matches!(i, Item::SessionFile(_))), "its files");
    choose(&mut picker, |i| matches!(i, Item::Session { id: 1, .. }));
    assert!(picker.fold_selected_session(true), "← collapses");
    paint(&mut picker, &recent);
    assert!(!picker.items.iter().any(|i| matches!(i, Item::SessionWindow { .. })));
    choose(&mut picker, |i| matches!(i, Item::Action { .. }));
    assert!(!picker.fold_selected_session(true), "not a session: the key goes on");
}

/// Its filter is the app's search field: typed into, ⌘A selects it, a press and a drag
/// select in it (nothing dragged in the list), its caret only while it has the keys, × (a
/// hand over it) empties it and the whole list comes back.
#[test]
fn its_filter_is_the_shared_field_with_its_clear_button() {
    let (recent, _, _) = sample();
    let mut picker = ProjectsPicker { focused: true, ..Default::default() };
    picker.type_text("inner");
    picker.select_all();
    assert_eq!(picker.query.input.selected_text(), "inner");
    paint(&mut picker, &recent);
    assert!(picker.query.shows_caret(), "it has the keys: its caret");
    let field = picker.query.area();
    let start = Point::new(field.min_x() + 40.0, field.min_y() + field.size.height / 2.0);
    assert_eq!(picker.hit(start), None);
    assert!(picker.pressed(), "a press in it: a drag selects");
    assert!(picker.drag(Point::new(field.min_x() + 400.0, start.y)));
    assert_eq!(picker.release(), None, "nothing chosen in the list");
    let clear = picker.query.clear_area().expect("× shown with text");
    let on = Point::new(clear.min_x() + 2.0, clear.min_y() + 2.0);
    assert!(picker.over_clickable(on));
    assert_eq!(picker.hit(on), None);
    assert!(!picker.has_query(), "× emptied it");
    picker.focused = false;
    paint(&mut picker, &recent);
    assert!(!picker.query.shows_caret(), "another field has the keys: no caret here");
    assert!(picker.items.iter().any(|i| matches!(i, Item::Group { .. })), "the whole list back");
}

/// A section's title folds it (a click anywhere on it), its title staying; the history's
/// "New group" still answers on its title.
#[test]
fn a_section_title_folds_and_opens_its_section() {
    let (mut recent, ..) = sample();
    recent.sessions = sample_sessions();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    let title = |picker: &ProjectsPicker, section: Section| {
        let i = picker.items.iter().position(|i| i.section() == Some(section)).unwrap();
        rect_of(picker, i).unwrap()
    };
    let count = |picker: &ProjectsPicker, f: fn(&Item) -> bool| {
        picker.items.iter().filter(|i| f(i)).count()
    };
    let is_session = |i: &Item| matches!(i, Item::Session { .. });
    let is_project = |i: &Item| matches!(i, Item::Project { .. } | Item::Group { .. });
    assert_eq!(count(&picker, is_session), 2);
    let sessions = title(&picker, Section::Sessions);
    let action = picker.hit(Point::new(sessions.min_x() + 40.0, sessions.max_y() - 6.0));
    assert_eq!(action, Some(PickerAction::ToggleSection(Section::Sessions)));
    let action = action.unwrap();
    assert!(action.keeps_open() && picker.toggle_fold(&action));
    paint(&mut picker, &recent);
    assert_eq!(count(&picker, is_session), 0, "folded");
    assert!(picker.items.iter().any(|i| matches!(i, Item::FoldHeader(_, Section::Sessions))));
    // The projects' history: folded by its title, "New group" still its own.
    let new_group = button_on(&picker, |i| matches!(i, Item::HistoryHeader(_)));
    let at = Point::new(new_group.min_x() + 4.0, new_group.min_y() + 4.0);
    assert_eq!(picker.hit(at), Some(PickerAction::NewGroup));
    let history = title(&picker, Section::Projects);
    let action = picker.hit(Point::new(history.min_x() + 40.0, history.max_y() - 6.0)).unwrap();
    assert!(picker.toggle_fold(&action));
    paint(&mut picker, &recent);
    assert_eq!(count(&picker, is_project), 0, "folded");
    assert!(picker.toggle_fold(&action));
    paint(&mut picker, &recent);
    assert!(count(&picker, is_project) > 0, "open again");
}

/// The keys reach a section's title: the list starts on a row (↵ opens it), ↑ from the
/// section's first row lands on its title, ↵ there folds the section, and it's told for ← / →.
#[test]
fn the_keys_reach_a_section_s_title() {
    let (mut recent, ..) = sample();
    recent.sessions = sample_sessions();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    assert_eq!(picker.selected_section(), None, "a row first, not a title");
    choose(&mut picker, |i| matches!(i, Item::Session { .. }));
    picker.step(-1);
    assert_eq!(picker.selected_section(), Some(Section::Sessions), "↑ from its first row");
    let action = picker.confirm();
    assert_eq!(action, Some(PickerAction::ToggleSection(Section::Sessions)));
    picker.set_folded(Section::Sessions, true);
    paint(&mut picker, &recent);
    assert!(picker.is_folded(Section::Sessions));
    assert_eq!(picker.selected_section(), Some(Section::Sessions), "the title stays chosen");
    // Down to the history's title: it folds the projects.
    while picker.selected_section() != Some(Section::Projects) {
        picker.step(1);
    }
    assert_eq!(picker.confirm(), Some(PickerAction::ToggleSection(Section::Projects)));
    // Landed on by rows moving under the kept index (not by the keys): a row instead.
    picker.step(1);
    choose(&mut picker, |i| matches!(i, Item::HistoryHeader(_)));
    paint(&mut picker, &recent);
    assert_eq!(picker.selected_section(), None, "never left on a title by itself");
    // Their keys, as saved.
    assert_eq!(Section::ALL.map(Section::key), ["sessions", "projects"]);
}

/// ↑ on the first row goes round to the last, ↓ on the last back to the first.
#[test]
fn the_arrows_go_round_the_list() {
    let (recent, ..) = sample();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    let first = picker.tree.0.list().chosen().cloned();
    assert_eq!(first, Some(Key::Action(0)), "the first row");
    picker.step(-1);
    let last = picker.tree.0.list().chosen().cloned();
    assert_eq!(last, Some(Key::Project(PathBuf::from("/w/d"))), "↑ from the top: the end");
    picker.step(1);
    let top = picker.tree.0.list().chosen().cloned();
    assert_eq!(top, first, "↓ from the end: the top");
}

/// A list longer than its room: its scrollbar goes in its lane right of the rows (never over
/// them), and its thumb dragged scrolls the list.
#[test]
fn the_scrollbar_goes_beside_the_rows_and_drags() {
    let paths: Vec<String> = (0..20).map(|i| format!("/w/p{i}")).collect();
    let model = RecentProjects::of(paths.iter().map(PathBuf::from).collect());
    let projects = paths.iter().map(|p| project(p)).collect();
    let recent = RecentList { model, projects, sessions: Vec::new() };
    let mut picker = ProjectsPicker::default();
    paint_in(&mut picker, &recent, 400.0);
    let rows = picker.list;
    let on_bar = Point::new(rows.max_x() + 7.0, rows.min_y() + 20.0);
    assert!(picker.tree.0.list().on_bar(on_bar), "in its lane, right of the rows");
    assert!(!picker.tree.0.list().on_bar(Point::new(rows.max_x() - 4.0, on_bar.y)));
    // Hidden at rest, it shows once the list scrolls (the wheel, as a user's).
    picker.scroll_by(4.0);
    paint_in(&mut picker, &recent, 400.0);
    picker.hover(on_bar);
    assert_eq!(picker.hit(on_bar), None);
    assert!(picker.pressed(), "its thumb held");
    let before = picker.tree.0.list().offset();
    picker.drag(Point::new(on_bar.x, on_bar.y + 120.0));
    picker.release();
    assert!(picker.tree.0.list().offset() > before, "dragged: scrolled further");
}

/// A project dropped on a group's top or bottom edge goes into it (a project has no place
/// among groups), on the history title's edge into the recent group.
#[test]
fn a_project_dropped_on_a_group_s_edge_goes_into_it() {
    let (recent, clients, _) = sample();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    let row = row_of(&picker, "Clients");
    assert_eq!(drop_on(&mut picker, "c", at(row, 0.1)), moved("/w/c", clients, Place::Anywhere));
    let title = row_where(&picker, |i| matches!(i, Item::HistoryHeader(_)));
    assert_eq!(drop_on(&mut picker, "a", at(title, 0.9)), moved("/w/a", RECENT, Place::Anywhere));
}

/// A group dropped on its own row moves nowhere (the recent group too).
#[test]
fn a_group_dropped_on_itself_stays() {
    let (recent, ..) = sample();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    let name = i18n::t("home.recent_group");
    let row = row_of(&picker, &name);
    for part in [0.1, 0.9] {
        assert_eq!(drop_on(&mut picker, &name, at(row, part)), None, "at {part}");
    }
    // Dragged away, then back onto its middle.
    picker.hit(center(row));
    picker.drag(at(row_of(&picker, "c"), 0.5));
    picker.drag(center(row));
    assert_eq!(picker.release(), None, "back on its middle");
}

/// Filtering an open project's files: the files found after the first listing take the
/// choice made by itself, so ↵ opens the first one; a row the keys chose stays.
#[test]
fn the_first_file_found_is_chosen_when_the_files_arrive() {
    let found = HomeFile {
        name: "file.php".into(),
        detail: String::new(),
        path: PathBuf::from("/w/file.php"),
        icon: None,
    };
    let mut picker = ProjectsPicker::default();
    picker.type_text("file");
    picker.rebuild_project(&[], true);
    paint_listed(&mut picker);
    assert!(matches!(picker.tree.0.list().chosen(), Some(Key::Action(_))), "an action first");
    picker.rebuild_project(std::slice::from_ref(&found), true);
    paint_listed(&mut picker);
    assert_eq!(picker.confirm(), Some(PickerAction::OpenPath(found.path.clone())));
    // Chosen by the keys: kept.
    picker.step(-1);
    let keyed = picker.tree.0.list().chosen().cloned();
    picker.rebuild_project(std::slice::from_ref(&found), true);
    paint_listed(&mut picker);
    assert_eq!(picker.tree.0.list().chosen().cloned(), keyed);
}

/// The current project's row is found wherever the keys are.
#[test]
fn the_current_project_s_row_is_found_wherever_the_keys_are() {
    let (recent, ..) = sample();
    let mut picker = ProjectsPicker::default();
    picker.rebuild(Some(&project("/w/c")), &recent);
    paint_listed(&mut picker);
    choose(&mut picker, |i| matches!(i, Item::Action { .. }));
    assert!(picker.project_row(Path::new("/w/c")).is_some());
}

/// A past session's file is known by its place in its window: rows listed above it never
/// change its key.
#[test]
fn a_session_s_file_is_keyed_by_its_place_in_its_window() {
    let (mut recent, ..) = sample();
    recent.sessions = sample_sessions();
    let mut picker = ProjectsPicker::default();
    paint(&mut picker, &recent);
    assert!(picker.toggle_fold(&PickerAction::ToggleSession(1)));
    paint(&mut picker, &recent);
    assert!(picker.toggle_fold(&PickerAction::ToggleSessionWindow(1, 0)));
    paint(&mut picker, &recent);
    let i = picker.items.iter().position(|i| matches!(i, Item::SessionFile(_))).unwrap();
    assert_eq!(picker.listed.key(i), Some(&Key::SessionFile(1, 0, 0)));
}
