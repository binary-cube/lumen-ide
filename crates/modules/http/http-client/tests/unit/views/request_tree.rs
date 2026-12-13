//! The tree: folders opened and closed, a request chosen, the search narrowing it and Esc
//! clearing it, the keys walking it; names typed on their rows, kept when the keyboard
//! goes; its menus.

use super::*;
use crate::collections::{Listed, RequestFile};
use render_api::Layer;
use text_layout::TextSystem;
use ui_components::ds::Pen;

fn tree(within: &str) -> RequestTree {
    let listed = |label: &str, method: &str, line| Listed {
        label: label.into(),
        method: method.into(),
        line,
        hash: 0,
    };
    let listing = Listing {
        files: vec![RequestFile {
            path: "http/users/users.http".into(),
            requests: vec![listed("login", "POST", 1), listed("me", "GET", 5)],
        }],
        folders: vec!["http".into(), "http/users".into(), "http/users/admin".into()],
    };
    let mut t =
        if within.is_empty() { RequestTree::project() } else { RequestTree::collection(within) };
    t.work.send(ListingMessage::Set(listing));
    t.work.drain();
    t.filtered();
    t
}

fn key(t: &mut RequestTree, k: ViewerKey) -> bool {
    t.edit_key(k, KeyReach::default())
}

/// The tree drawn (300 × 500): its rows laid where the mouse finds them.
fn painted(t: &mut RequestTree) {
    let palette = ui_components::palette::Palette::dark();
    let icons = icons::Icons::builtin();
    let (mut text, mut scene) = (TextSystem::new(), render_api::Scene::default());
    t.paint(ViewerPaint {
        bounds: Rect::new((0.0, 0.0), (300.0, 500.0)),
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
}

/// A point on row `i`'s label, as drawn last.
fn on_row(t: &RequestTree, i: usize) -> Point {
    let (r, _) = t.tree.0.list().drawn().iter().find(|(_, n)| *n == i).expect("row drawn");
    Point::new(r.min_x() + 120.0, r.center().y)
}

/// Where the shared tree's field names a collection: under which folder (a new one), or
/// which folder it renames.
fn named(t: &RequestTree) -> (Option<RowKey>, Option<RowKey>) {
    let list = t.tree.0.list();
    (list.new_item().and_then(|n| n.under.clone()), list.edited().cloned())
}

#[test]
fn folders_open_and_close_and_a_request_is_chosen() {
    let mut t = tree("");
    assert_eq!(t.rows.len(), 5, "http, users, admin, two requests");
    t.activate(1, true);
    assert_eq!(t.rows.len(), 2, "users closed");
    t.activate(1, true);
    // A request: asked for (no project here: nothing to open it with).
    t.activate(3, true);
    assert!(t.take_action().is_none());
}

#[test]
fn the_search_narrows_and_esc_clears_it() {
    let mut t = tree("");
    assert!(t.text_input("log"));
    assert_eq!(t.rows.len(), 3, "http, users, login");
    assert!(key(&mut t, ViewerKey::Escape));
    assert_eq!(t.rows.len(), 5);
    assert!(!key(&mut t, ViewerKey::Escape), "nothing to clear");
}

/// A line break typed or pasted into the search is a space (the shared field's one rule).
#[test]
fn a_line_break_in_the_search_is_a_space() {
    let mut t = tree("");
    assert!(t.text_input("lo\ng"));
    assert_eq!(t.filter.text(), "lo g");
}

#[test]
fn the_rows_are_walked_with_the_keys() {
    let mut t = tree("");
    assert!(key(&mut t, ViewerKey::Down));
    assert_eq!(t.chosen_row(), Some(0));
    assert!(key(&mut t, ViewerKey::Left));
    assert_eq!(t.rows.len(), 1, "← closes the folder");
    assert!(key(&mut t, ViewerKey::Right));
    assert_eq!(t.rows.len(), 5, "→ opens it");
    assert!(key(&mut t, ViewerKey::End));
    assert_eq!(t.chosen_row(), Some(4));
    assert!(key(&mut t, ViewerKey::Left));
    assert_eq!(t.chosen_row(), Some(1), "← on a request: to its folder");
    assert!(key(&mut t, ViewerKey::Home));
    assert_eq!(t.chosen_row(), Some(0));
}

#[test]
fn a_collection_is_named_on_its_row_and_kept_when_the_keyboard_goes() {
    let mut t = tree("");
    t.menu_row = Some(1);
    assert!(t.menu_command("row-new-collection"));
    let users = Some(RowKey::Folder("http/users".into()));
    assert_eq!(named(&t), (users.clone(), None), "a row of its own, first in its folder");
    assert!(t.wants_text());
    assert!(t.text_input("a/b"));
    assert!(key(&mut t, ViewerKey::Enter));
    assert!(t.naming.is_some(), "not a name: asked again");
    assert_eq!(t.tree.0.list().edit_error(), Some(i18n::t("http.bad_name").as_str()), "told why");
    assert_eq!(t.tree.0.list().field().map(|f| f.text().to_owned()).as_deref(), Some("a/b"));
    assert!(t.take_action().is_none(), "in its field only");
    assert!(key(&mut t, ViewerKey::Escape));
    assert!(t.naming.is_none() && !t.tree.0.list().is_editing(), "Esc gives it up");
    // Renamed on its own row, its name to be typed over.
    t.menu_row = Some(1);
    assert!(t.menu_command("row-rename"));
    assert_eq!(named(&t), (None, users));
    assert_eq!(t.selected_text().as_deref(), Some("users"));
    // Nothing typed and the keyboard gone: nothing done.
    t.focus_lost();
    assert!(t.naming.is_none() && !t.tree.0.list().is_editing());
    // From the empty area: a new collection in the project's collections' folder.
    t.menu_row = None;
    assert!(t.menu_command("row-new-collection"));
    assert_eq!(named(&t).0, Some(RowKey::Folder("http".into())), "first in `http`");
}

/// A request is renamed on its own row, as a folder is: its name to be typed over; the same
/// name changes nothing; another (any text: it's written in its file) is written on a worker;
/// F2's way in (`rename_chosen`) renames the chosen row.
#[test]
fn a_request_is_renamed_on_its_row() {
    use kernel::work::{Manual, Runner};
    let scratch = kernel::Scratch::new("http-rename");
    let mut t = tree("");
    let listing = t.listing().as_ref().clone();
    // Its reads held (never run): the rows stay the ones given.
    let manual: Arc<dyn Runner> = Arc::new(Manual::new());
    t.work = reactive::Store::run_by(RequestListing::default(), manual);
    let project = Project { root: scratch.path().to_owned(), files: Vec::new() };
    t.set_project(Some(Arc::new(project)), None);
    t.work.send(ListingMessage::Set(listing));
    t.work.drain();
    t.filtered();
    t.menu_row = Some(3);
    assert!(t.menu_command("row-rename"));
    let login = Some(RowKey::Request("http/users/users.http".into(), 0));
    assert_eq!(named(&t), (None, login));
    assert_eq!(t.selected_text().as_deref(), Some("login"));
    assert!(key(&mut t, ViewerKey::Enter));
    assert!(t.naming.is_none() && t.take_action().is_none(), "the same name: nothing done");
    t.menu_row = Some(3);
    assert!(t.menu_command("row-rename"));
    assert!(t.text_input("sign in / out"));
    assert!(key(&mut t, ViewerKey::Enter));
    assert!(t.naming.is_none() && !t.tree.0.list().is_editing());
    assert!(t.take_action().is_some(), "written on a worker");
    // The keys: the chosen row renamed in its place.
    assert!(key(&mut t, ViewerKey::Down) && key(&mut t, ViewerKey::Down));
    assert!(t.rename_chosen());
    assert!(matches!(t.naming, Some(Naming::Rename { .. } | Naming::RenameRequest { .. })));
    assert!(!t.rename_chosen(), "once at a time");
    assert!(key(&mut t, ViewerKey::Escape));
    assert!(t.naming.is_none(), "Esc gives it up");
}

/// A name typed and the mouse pressed away is taken as Enter takes it (not a name here: told
/// why, given up, as the keyboard going would).
#[test]
fn a_name_typed_is_taken_by_a_press_away() {
    let mut t = tree("");
    painted(&mut t);
    t.new_collection(None);
    assert!(t.text_input("a/b"));
    let away = on_row(&t, 0);
    t.press(away, 1);
    assert!(t.take_action().is_some(), "taken: told why");
    assert!(t.naming.is_none() && !t.tree.0.list().is_editing(), "given up");
}

#[test]
fn a_collection_s_tree_makes_what_s_new_in_it() {
    let mut t = tree("http/users");
    assert_eq!(t.rows.len(), 3, "admin, two requests");
    t.new_collection(None);
    assert_eq!(t.naming.clone(), Some(Naming::NewCollection { parent: "http/users".into() }));
    assert_eq!(named(&t), (None, None), "at its top");
    assert!(t.tree.0.list().new_item().is_some());
}

#[test]
fn menus_differ_by_row() {
    let mut t = tree("");
    painted(&mut t);
    let ids = |entries: Vec<ViewMenuEntry>| -> Vec<String> {
        entries
            .iter()
            .filter_map(|e| match e {
                ViewMenuEntry::Item { id, .. } => Some(id.clone()),
                _ => None,
            })
            .collect()
    };
    let folder = ids(t.menu_at(on_row(&t, 1), true).unwrap());
    assert!(
        folder.contains(&"row-open-collection".to_owned())
            && folder.contains(&"row-rename".to_owned())
    );
    let request = ids(t.menu_at(on_row(&t, 3), true).unwrap());
    assert!(
        request.contains(&"row-delete".to_owned()) && request.contains(&"row-rename".to_owned())
    );
    let empty = ids(t.menu_at(Point::new(40.0, 440.0), true).unwrap());
    assert!(empty.contains(&"row-new-collection".to_owned()));
}

/// A folder pressed and moved a little is never dragged: let go, it folds (a slip of the
/// mouse).
#[test]
fn a_folder_isn_t_dragged() {
    let mut t = tree("");
    painted(&mut t);
    let users = on_row(&t, 1);
    t.press(users, 1);
    assert!(!t.drag(Point::new(users.x + 20.0, users.y + 20.0)), "not dragged");
    t.release();
    assert_eq!(t.rows.len(), 2, "folded");
}

/// Its rows are whole without a paint (a fold slides them away from a key or a click): a
/// folder's icon, a request's method, in the colors kept.
#[test]
fn rows_have_their_icons_outside_a_paint() {
    use ui_components::list_view::{ListSource, RowIcon};
    let t = tree("");
    let source = rows::requests!(t);
    let muted = ui_components::palette::Palette::dark().text_muted;
    assert!(matches!(source.row(0).icon, RowIcon::Folder { color, .. } if color == muted));
    assert!(matches!(source.row(3).icon, RowIcon::Word { text: "POST", .. }));
}

/// A request goes into another folder than its own; on the top level only while over a row
/// (let go past the last row, it stays).
#[test]
fn where_a_dragged_request_may_go() {
    use ui_components::list_view::DropInto;
    let from = RowKey::Request("http/users/users.http".into(), 0);
    let folder = |f: &str| DropInto::Folder(RowKey::Folder(f.into()));
    assert!(input::goes((&from, &folder("http/users/admin")), ("", true)));
    assert!(!input::goes((&from, &folder("http/users")), ("", true)), "its own");
    assert!(input::goes((&from, &DropInto::Top), ("", true)), "over a top row");
    assert!(!input::goes((&from, &DropInto::Top), ("", false)), "past the last row");
    let folder_key = RowKey::Folder("http".into());
    assert!(!input::goes((&folder_key, &DropInto::Top), ("", true)), "folders don't move");
}

/// A name refused keeps its field as it was: ⌘Z still takes back what was typed.
#[test]
fn a_name_refused_keeps_its_field() {
    let mut t = tree("");
    t.new_collection(None);
    assert!(t.text_input("a/b"));
    assert!(key(&mut t, ViewerKey::Enter));
    assert!(t.naming.is_some());
    assert!(t.edit_command("undo"));
    let text = t.tree.0.list().field().map(|f| f.text().to_owned());
    assert_ne!(text.as_deref(), Some("a/b"), "its undo kept");
}

/// The rows answer the mouse: a click on a folder folds it, on a request opens it (no
/// project here: nothing asked), a double click on a folder opens its collection.
#[test]
fn a_click_folds_and_a_double_click_opens_the_collection() {
    let mut t = tree("");
    painted(&mut t);
    let users = on_row(&t, 1);
    t.press(users, 1);
    assert!(t.release());
    assert_eq!(t.rows.len(), 2, "users closed");
    painted(&mut t);
    t.press(users, 1);
    t.release();
    assert_eq!(t.rows.len(), 5, "opened again");
    painted(&mut t);
    t.press(users, 2);
    t.release();
    match t.take_action() {
        Some(TreeAction::OpenCollection(path)) => assert_eq!(path, "http/users"),
        other => panic!("{other:?}"),
    }
    assert_eq!(t.rows.len(), 5, "not folded by the double click");
}

/// A request dragged over a folder (or one of its requests) would go into that folder: the
/// one lit; over its own folder nothing moves, nothing is lit.
#[test]
fn a_dragged_request_lights_the_folder_it_would_go_into() {
    let mut t = tree("");
    painted(&mut t);
    let login = t.rows.iter().position(|r| matches!(r, Row::Request { request: 0, .. })).unwrap();
    let from = on_row(&t, login);
    t.press(from, 1);
    assert!(t.drag(Point::new(from.x, from.y - 12.0)));
    // Over `admin` (a folder of its own): it goes there.
    t.drag(on_row(&t, 2));
    let target = |t: &RequestTree| t.tree.0.list().drop_target().cloned();
    assert_eq!(target(&t), Some(RowKey::Folder("http/users/admin".into())));
    // Over the other request of its own file: nothing moves.
    t.drag(on_row(&t, login + 1));
    assert_eq!(target(&t), None);
    // Over `http`: it goes there.
    t.drag(on_row(&t, 0));
    assert_eq!(target(&t), Some(RowKey::Folder("http".into())));
    t.release();
    assert!(t.take_action().is_none(), "no project here: nothing to move it with");
}

/// The tree with sixty requests in `http/users` (more than fit).
fn long_tree() -> RequestTree {
    let mut t = tree("");
    let many: Vec<Listed> = (0..60)
        .map(|n| Listed { label: format!("r{n}"), method: "GET".into(), line: n, hash: 0 })
        .collect();
    let mut listing = (**t.listing()).clone();
    listing.files[0].requests = many;
    t.work.send(ListingMessage::Set(listing));
    t.work.drain();
    t.filtered();
    t
}

/// A row chosen after the rows were listed anew (a request just made, at the end) is
/// scrolled into view once they're laid out.
#[test]
fn a_row_made_at_the_end_is_scrolled_into_view() {
    let mut t = long_tree();
    t.tree.0.list_mut().scroll_to(1.0e6);
    painted(&mut t);
    // A request made at the end: listed anew, chosen at once.
    let mut listing = (**t.listing()).clone();
    let made = Listed { label: "made".into(), method: "GET".into(), line: 999, hash: 0 };
    listing.files[0].requests.push(made);
    t.work.send(ListingMessage::Set(listing));
    t.work.drain();
    t.filtered();
    let last = t.rows.len() - 1;
    t.select(last);
    painted(&mut t);
    assert!(t.tree.0.list().drawn().iter().any(|(_, n)| *n == last), "shown");
    assert_eq!(t.chosen_row(), Some(last));
}

/// The rows scroll by the wheel and their thumb; the bar keeps its cursor while held.
#[test]
fn the_rows_scroll_by_the_wheel_and_their_thumb() {
    let mut t = long_tree();
    painted(&mut t);
    t.hover(on_row(&t, 2));
    assert!(t.scroll(40.0), "the wheel");
    assert!(t.tree.0.list().offset() > 0.0);
    // Its thumb at the top, taken and dragged down.
    t.tree.0.list_mut().scroll_to(0.0);
    painted(&mut t);
    let lane = (0..300).rev().map(|x| Point::new(x as f32, 60.0));
    let bar = lane.into_iter().find(|p| t.tree.0.list().on_bar(*p)).expect("its bar");
    t.hover(bar);
    assert_eq!(t.cursor_at(bar), Some(ui_components::scrollbar::CURSOR));
    t.press(bar, 1);
    let before = t.tree.0.list().offset();
    t.drag(Point::new(bar.x - 80.0, bar.y + 40.0));
    assert_eq!(
        t.cursor_at(Point::new(bar.x - 80.0, bar.y + 40.0)),
        Some(ui_components::scrollbar::CURSOR)
    );
    let after = t.tree.0.list().offset();
    t.release();
    assert!(after > before, "dragged down: the rows follow ({before} → {after}, bar at {bar:?})");
}

/// A project as the queries port tells it: its root, a fixed list of its files (the
/// project's index, not up to date with a file just made).
struct Project {
    root: PathBuf,
    files: Vec<String>,
}

impl ProjectQueries for Project {
    fn paths(&self, _: &workspace::PathQuery<'_>) -> workspace::PathResults {
        workspace::PathResults::default()
    }
    fn symbols(&self, _: &code_intelligence::SymbolQuery<'_>) -> Vec<code_intelligence::SymbolHit> {
        Vec::new()
    }
    fn text(&self, _: &text_search::SearchQuery) -> Vec<text_search::Hit> {
        Vec::new()
    }
    fn files(&self, _: &workspace::FileFilter) -> Vec<PathBuf> {
        Vec::new()
    }
    fn class_diagram(&self, _: &str) -> Option<code_intelligence::ClassDiagram> {
        None
    }
    fn root(&self) -> PathBuf {
        self.root.clone()
    }
    fn file_list(&self) -> Arc<Vec<String>> {
        Arc::new(self.files.clone())
    }
    fn symbol_index(&self) -> code_intelligence::SymbolIndex {
        code_intelligence::SymbolIndex::default()
    }
    fn language_of(&self, _: &std::path::Path) -> String {
        "http".to_owned()
    }
    fn generation(&self) -> u64 {
        1
    }
    fn list_dir(&self, _: &std::path::Path) -> std::io::Result<Vec<workspace::DirEntry>> {
        Ok(Vec::new())
    }
    fn file_icon(&self, _: &str) -> (&'static str, String) {
        ("file", String::new())
    }
}

/// A request made at the project's root (outside the collections' folder) shows at once,
/// though the project's list of files doesn't have its file yet (built again meanwhile).
#[test]
fn a_request_made_at_the_root_shows_before_the_project_lists_it() {
    let root = std::env::temp_dir().join(format!("http-made-{:x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("requests.http"), "### A request\nGET https://example.com\n").unwrap();
    let mut t = RequestTree::project();
    t.set_project(Some(Arc::new(Project { root: root.clone(), files: Vec::new() })), None);
    t.work.send(ListingMessage::Made(Made::Request("requests.http".into(), 0)));
    t.refresh();
    kernel::eventually::surely(
        "the request never showed",
        std::time::Duration::from_secs(5),
        || {
            if !(!t.rows.iter().any(|r| matches!(r, Row::Request { .. }))) {
                return true;
            }
            t.poll();
            false
        },
    );
    kernel::scratch::remove_all(&root);
}

/// The search is the app's search field: ⌘A selects it, ⌘X cuts it (every row again), ⌘Z
/// brings it back; a press on its × empties it and lists every row; a name being typed has
/// the keys alone (the search's caret goes).
#[test]
fn the_search_edits_and_empties_as_the_app_s_field() {
    let mut t = tree("");
    assert!(t.text_input("log"));
    assert!(t.edit_command("select_all"));
    assert_eq!(t.selected_text().as_deref(), Some("log"), "⌘A: all of it");
    assert!(t.edit_command("cut"));
    assert_eq!(t.rows.len(), 5, "⌘X: every row");
    assert!(t.edit_command("undo"));
    assert_eq!(t.rows.len(), 3, "⌘Z: narrowed again");
    // Drawn where its field is, its × empties it.
    t.field = Rect::new((0.0, 0.0), (240.0, 30.0));
    let palette = ui_components::palette::Palette::dark();
    let ctx = ds::Ctx::new(&palette, 1.0);
    let (mut layer, mut text) = (Layer::default(), TextSystem::new());
    let icons = icons::Icons::builtin();
    t.filter.paint(
        &mut Pen { layer: &mut layer, text: &mut text, icons: &icons, ds: &ctx },
        (t.field, true),
        "",
    );
    // × is centered this far from the field's right edge (the shared field's room for it).
    let clear = Point::new(t.field.max_x() - 17.0, t.field.min_y() + 15.0);
    assert_eq!(t.cursor_at(clear), Some(ViewerCursor::Pointer));
    t.press(clear, 1);
    assert!(t.filter.text().is_empty());
    assert_eq!(t.rows.len(), 5, "× empties it: every row");
    // A name typed: the search no longer has the keys.
    t.new_collection(None);
    assert!(!t.typing && t.naming.is_some());
    assert!(t.edit_command("select_all"), "⌘A: the name's");
}

/// One read at a time: a burst of writes while one runs is read once more after it, never a
/// read each.
#[test]
fn writes_while_reading_are_read_once_after() {
    use kernel::work::{Manual, Runner};
    let manual = Arc::new(Manual::new());
    let mut t = RequestTree::project();
    t.work =
        reactive::Store::run_by(RequestListing::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    let root = std::env::temp_dir().join(format!("http-burst-{:x}", kernel::id::new_uuid()));
    t.set_project(Some(Arc::new(Project { root, files: Vec::new() })), None);
    for _ in 0..3 {
        t.refresh();
        t.poll();
    }
    assert_eq!(manual.run_all(), 1, "the first read");
    t.poll();
    assert_eq!(manual.run_all(), 1, "the writes, read once");
    t.poll();
    assert_eq!(manual.run_all(), 0, "nothing more");
    assert!(t.wrote_since(), "its owner told of the writes");
}

/// The project's queries asked again come through the listing's inbox (from the host, on
/// any thread): the same project keeps its folds; another project's come from nothing.
#[test]
fn fresher_queries_keep_the_folds_another_project_drops_them() {
    let root = std::env::temp_dir().join(format!("http-fresh-{:x}", kernel::id::new_uuid()));
    let mut t = RequestTree::project();
    t.set_project(Some(Arc::new(Project { root: root.clone(), files: Vec::new() })), None);
    t.collapsed.insert("http".into());
    let fresh = t.fresh_queries();
    let _ = fresh.send(ListingMessage::Project(Some(Arc::new(Project {
        root: root.clone(),
        files: vec!["a.http".into()],
    }))));
    t.poll();
    assert!(t.collapsed.contains("http"), "the same project: its folds stay");
    let _ = fresh.send(ListingMessage::Project(Some(Arc::new(Project {
        root: root.join("other"),
        files: Vec::new(),
    }))));
    t.poll();
    assert!(t.collapsed.is_empty(), "another project: read from nothing");
}

/// A request's new name shows at Enter, before it's written; a read begun before the write
/// keeps it; the first read after the write has the disk's again (whatever it says).
#[test]
fn a_new_name_shows_at_once() {
    use kernel::work::{Manual, Runner};
    let scratch = kernel::Scratch::new("http-renamed");
    let file = scratch.path().join("http/requests.http");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "### Old\nGET https://a.test\n").unwrap();
    let manual = Arc::new(Manual::new());
    let mut t = RequestTree::project();
    t.work =
        reactive::Store::run_by(RequestListing::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    let project = Project { root: scratch.path().to_owned(), files: Vec::new() };
    t.set_project(Some(Arc::new(project)), None);
    let read = |t: &mut RequestTree| {
        t.poll();
        manual.run_all();
        t.poll();
    };
    read(&mut t);
    let label = |t: &RequestTree| t.listing().files[0].requests[0].label.clone();
    assert_eq!(label(&t), "Old");
    // A read begun before the write.
    t.refresh();
    t.poll();
    let at = t.rows.iter().position(|r| matches!(r, Row::Request { .. })).unwrap();
    assert!(t.rename_row(at));
    assert!(t.text_input("New"));
    assert!(key(&mut t, ViewerKey::Enter));
    assert_eq!(label(&t), "New", "shown at Enter");
    manual.run_all();
    t.poll();
    assert_eq!(label(&t), "New", "kept over the read begun before its write");
    // Its write done (as the job does it: the file, then `Stale`).
    std::fs::write(&file, "### New\nGET https://a.test\n").unwrap();
    t.refresh();
    read(&mut t);
    assert_eq!(label(&t), "New");
    std::fs::write(&file, "### Other\nGET https://a.test\n").unwrap();
    t.refresh();
    read(&mut t);
    assert_eq!(label(&t), "Other", "the disk's again");
}

/// A folder's new name shows at Enter, its requests and folders under it moved with it,
/// its folds kept and the row still chosen.
#[test]
fn a_folder_s_new_name_shows_at_once() {
    use kernel::work::{Manual, Runner};
    let scratch = kernel::Scratch::new("http-folder-renamed");
    let mut t = tree("");
    let listing = t.listing().as_ref().clone();
    let manual: Arc<dyn Runner> = Arc::new(Manual::new());
    t.work = reactive::Store::run_by(RequestListing::default(), manual);
    let project = Project { root: scratch.path().to_owned(), files: Vec::new() };
    t.set_project(Some(Arc::new(project)), None);
    t.listed(listing);
    t.poll();
    t.collapsed.insert(crate::collections::collapse_key("http/users/admin"));
    t.filtered();
    let users =
        t.rows.iter().position(|r| matches!(r, Row::Folder { path, .. } if path == "http/users"));
    assert!(t.rename_row(users.unwrap()));
    assert!(t.text_input("people"));
    assert!(key(&mut t, ViewerKey::Enter));
    let listing = t.listing();
    assert!(listing.folders.contains(&"http/people/admin".to_owned()), "{:?}", listing.folders);
    assert_eq!(listing.files[0].path, "http/people/users.http");
    assert!(
        t.collapsed.contains(&crate::collections::collapse_key("http/people/admin")),
        "{:?}",
        t.collapsed
    );
    let chosen = t.chosen_row().and_then(|i| t.rows.get(i).cloned());
    assert!(matches!(chosen, Some(Row::Folder { path, .. }) if path == "http/people"));
    // With no project, nothing is shown (it couldn't be written).
    let mut t = tree("");
    let users =
        t.rows.iter().position(|r| matches!(r, Row::Folder { path, .. } if path == "http/users"));
    assert!(t.rename_row(users.unwrap()) && t.text_input("people"));
    assert!(key(&mut t, ViewerKey::Enter));
    assert!(t.listing().folders.contains(&"http/users".to_owned()));
}

/// A name taken is refused at Enter, from the list as read: the field kept, its edge in the
/// danger color, the user told; nothing shown or written. A folder's own name in another case
/// isn't another's.
#[test]
fn a_name_taken_is_refused_at_once() {
    let mut t = tree("");
    let me = t.rows.iter().position(|r| matches!(r, Row::Request { request: 1, .. })).unwrap();
    assert!(t.rename_row(me) && t.text_input("login"));
    assert!(key(&mut t, ViewerKey::Enter));
    assert!(t.naming.is_some() && t.tree.0.list().edit_error().is_some(), "asked again");
    assert!(t.take_action().is_none(), "told in its field only");
    assert_eq!(t.listing().files[0].requests[1].label, "me", "nothing shown");
    assert!(key(&mut t, ViewerKey::Escape));
    let users = Naming::Rename { path: "http/users".into() };
    assert!(t.refused(&users, "Users").is_none(), "itself in another case");
    let admin = Naming::Rename { path: "http/users/admin".into() };
    assert!(t.refused(&admin, "users.http").is_some(), "a file's name there");
    let new = Naming::NewCollection { parent: "http".into() };
    assert!(t.refused(&new, "Users").is_some(), "a folder there");
    assert!(t.refused(&new, "a/b").is_some(), "not a name");
    assert!(t.refused(&new, "orders").is_none());
}

/// A write finds its request by its block, else (the editor beside wrote it meanwhile) by its
/// place and its name; a request whose name changed too is gone.
#[test]
fn a_request_is_found_after_the_editor_wrote_it() {
    let before = "### one\nGET https://a.test\n\n### two\nGET https://b.test\n";
    let hash = http_requests::draft::block_hash("### two\nGET https://b.test");
    let sought = changes::Sought { hash, index: 1, label: "two".into() };
    assert_eq!(sought.in_text(before), Some(1));
    let edited = before.replace("b.test", "c.test");
    assert_eq!(sought.in_text(&edited), Some(1), "its URL changed: by its place and name");
    assert_eq!(sought.in_text(&edited.replace("### two", "### three")), None);
}

/// The files its writes wrote are told once, each as its write ends.
#[test]
fn the_files_written_are_told_once() {
    let mut t = tree("");
    let file = PathBuf::from("/p/http/a.http");
    t.work.send(ListingMessage::Wrote(vec![file.clone()]));
    t.work.drain();
    assert_eq!(t.take_written(), vec![file]);
    assert!(t.take_written().is_empty());
}
