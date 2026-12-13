use code_intelligence::{SymbolHit, SymbolQuery};
use ui_components::Painter;
use ui_components::{KeyReach, PanelContext, ToolPanel, ViewerCursor, ViewerKey};
use workbench_model::{EntriesRequest, ProjectView};
use workspace::{FileSystem as _, PathQuery};

use super::*;

/// A project on disk (a scratch folder), as the queries port tells it: the disk's entries,
/// a fixed list of its files for the search.
struct Disk {
    root: PathBuf,
    files: Vec<String>,
}

impl ProjectQueries for Disk {
    fn paths(&self, query: &PathQuery<'_>) -> workspace::PathResults {
        let folders: Vec<String> = vec!["src".into()];
        workspace::search_paths(&self.files, &folders, query)
    }
    fn symbols(&self, _: &SymbolQuery<'_>) -> Vec<SymbolHit> {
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
    fn language_of(&self, _: &Path) -> String {
        "php".to_owned()
    }
    fn generation(&self) -> u64 {
        1
    }
    fn list_dir(&self, dir: &Path) -> std::io::Result<Vec<DirEntry>> {
        fs_local::LocalFileSystem.read_dir(dir)
    }
    fn file_icon(&self, _: &str) -> (&'static str, String) {
        ("file", "php".to_owned())
    }
}

/// A scratch project: `src/User.php`, `index.php`; a panel showing it, laid out.
pub(super) fn project(name: &str) -> (PathBuf, ProjectPanel) {
    let root = std::env::temp_dir().join(format!("project-panel-{name}-{}", std::process::id()));
    kernel::scratch::remove_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/User.php"), "<?php\n").unwrap();
    std::fs::write(root.join("index.php"), "<?php\n").unwrap();
    let root = root.canonicalize().unwrap();
    let files = vec!["index.php".to_owned(), "src/User.php".to_owned()];
    let mut panel = ProjectPanel::new();
    let queries: Arc<dyn ProjectQueries> = Arc::new(Disk { root: root.clone(), files });
    panel.set_data(&ProjectView {
        project: Some(kernel::ProjectId::new()),
        queries: Some(queries),
        events: kernel::EventBus::new(),
        indexing: false,
    });
    panel.layout(Rect::new((0.0, 0.0), (240.0, 400.0)), 1.0);
    (root, panel)
}

/// The visible rows' names, in order.
/// The folders opened meanwhile put in the tree: they're read on the listing's thread (a
/// click never reads the disk), so a test waits for them as a frame would.
pub(super) fn settled(panel: &mut ProjectPanel) {
    panel.poll();
    kernel::eventually::surely("the folders are read", std::time::Duration::from_secs(10), || {
        if !(panel.in_flight > 0) {
            return true;
        }
        panel.poll();
        false
    });
}

pub(super) fn names(panel: &mut ProjectPanel) -> Vec<String> {
    let tree = panel.tree.as_mut().unwrap();
    let ids: Vec<_> = tree.visible_rows().iter().map(|r| r.id).collect();
    ids.into_iter().map(|id| tree.name(id).to_owned()).collect()
}

/// The panel's rows drawn, as a frame would (what's under the mouse is found as drawn).
pub(super) fn drawn(panel: &mut ProjectPanel) {
    let Some(tree) = panel.tree.as_mut() else { return };
    let icons = icons::Icons::builtin();
    let file = |_: &str| (icons.id_or_file("file"), kernel::Rgba::WHITE);
    let (mut text, mut scene) = (text_layout::TextSystem::new(), render_api::Scene::default());
    panel.view.paint(tree, (&mut text, &mut scene), ((&icons, &file), &|_| None));
}

/// Where row `name` is drawn (its middle), the rows drawn first.
pub(super) fn row(panel: &mut ProjectPanel, name: &str) -> Point {
    drawn(panel);
    let tree = panel.tree.as_mut().unwrap();
    let ids: Vec<_> = tree.visible_rows().iter().map(|r| r.id).collect();
    let i = ids.iter().position(|&id| tree.name(id) == name).unwrap();
    let b = panel.view.bounds();
    // As the view draws them: 6px of padding, then the rows.
    let h = ProjectTreeStyle::default().row_height;
    Point::new(b.min_x() + 40.0, b.min_y() + 6.0 + h * i as f32 + h / 2.0)
}

#[test]
fn the_project_comes_through_the_queries_and_another_one_starts_anew() {
    let (root, mut panel) = project("open");
    assert_eq!(panel.root(), Some(root.as_path()));
    assert!(names(&mut panel).contains(&"src".to_owned()));
    // A folder opened by a click is kept when the same project's files change.
    let src = row(&mut panel, "src");
    assert_eq!(panel.click(src), None);
    // Never read: read on the listing's thread, not by the click.
    assert_eq!(panel.in_flight, 1, "read in the background");
    settled(&mut panel);
    assert!(names(&mut panel).contains(&"User.php".to_owned()));
    // Read before: closed and opened again at once.
    let src = row(&mut panel, "src");
    panel.click(src);
    assert!(!names(&mut panel).contains(&"User.php".to_owned()));
    let src = row(&mut panel, "src");
    panel.click(src);
    assert_eq!(panel.in_flight, 0);
    assert!(names(&mut panel).contains(&"User.php".to_owned()));
    let queries = panel.queries.clone();
    panel.set_data(&ProjectView {
        project: Some(kernel::ProjectId::new()),
        queries,
        events: kernel::EventBus::new(),
        indexing: false,
    });
    assert!(names(&mut panel).contains(&"User.php".to_owned()));
    // No project: nothing shown.
    panel.set_data(&ProjectView {
        project: Some(kernel::ProjectId::new()),
        queries: None,
        events: kernel::EventBus::new(),
        indexing: false,
    });
    assert!(panel.tree().is_none());
    kernel::scratch::remove_all(&root);
}

#[test]
fn a_file_clicked_or_found_is_opened_where_typed() {
    let (root, mut panel) = project("open-file");
    let index = row(&mut panel, "index.php");
    // One click browses it (its group's provisional tab), two keep it.
    let browsed = workbench_model::FileOpening::of(root.join("index.php")).provisional();
    assert_eq!(panel.click(index), Some(ToolPanelAction::View(ViewerAction::Open(browsed))));
    let kept = workbench_model::FileOpening::of(root.join("index.php"));
    assert_eq!(panel.press(index, 2), Some(ToolPanelAction::View(ViewerAction::Open(kept))));
    // The search takes the keyboard, finds as typed, opens at the place written.
    panel.click(Point::new(60.0, 20.0));
    assert!(panel.wants_text());
    panel.text_input("User.php:12");
    assert!(panel.search.is_active());
    // Found on the search's thread: shown once it comes.
    kernel::eventually::surely("the search to end", std::time::Duration::from_secs(5), || {
        ToolPanel::poll(&mut panel)
    });
    assert!(panel.edit_key(ViewerKey::Enter));
    assert_eq!(
        panel.take_action(),
        Some(ToolPanelAction::View(ViewerAction::Open(
            workbench_model::FileOpening::of(root.join("src/User.php"))
                .written_at(Some(12), Some(1))
        )))
    );
    // Taken: the search is empty and the file shown in the tree.
    assert!(!panel.search.is_active());
    assert_eq!(panel.selection(), Some(root.join("src/User.php")));
    kernel::scratch::remove_all(&root);
}

#[test]
fn a_new_entry_is_checked_made_and_opened() {
    let (root, mut panel) = project("new");
    assert!(panel.header_action("new-file").is_none());
    assert!(panel.wants_text());
    // Taken: refused, nothing made.
    panel.text_input("index.php");
    panel.edit_key(ViewerKey::Enter);
    let refused = |panel: &ProjectPanel| panel.view.pending().and_then(|p| p.error.clone());
    let taken = i18n::tr!("files.name_exists", name = "index.php");
    assert_eq!(refused(&panel), Some(taken));
    assert!(panel.wants_text(), "still being typed");
    // A word erased with ⌥⌫, a free name typed.
    for _ in 0..4 {
        panel.edit_key_with(ViewerKey::Backspace, KeyReach { word: true, extend: false });
    }
    assert!(panel.view.input().is_some_and(|i| i.text().is_empty()));
    assert_eq!(refused(&panel), None, "nothing typed isn't wrong yet");
    panel.edit_key(ViewerKey::Enter);
    assert_eq!(refused(&panel), Some(i18n::t("files.name_empty")), "↵ on it is");
    panel.text_input("a?.php");
    assert_eq!(refused(&panel), Some(i18n::t("files.name_unusable")));
    panel.edit_key_with(ViewerKey::Backspace, KeyReach { word: true, extend: false });
    panel.view.input_mut().unwrap().set_text("");
    panel.text_input("new.php");
    assert!(panel.view.pending().is_some_and(|p| p.error.is_none()));
    panel.edit_key(ViewerKey::Enter);
    assert!(root.join("new.php").is_file());
    assert!(panel.view.pending().is_none());
    assert_eq!(panel.selection(), Some(root.join("new.php")));
    assert!(matches!(
        panel.take_action(),
        Some(ToolPanelAction::View(ViewerAction::Open(asked))) if asked.path == root.join("new.php")
    ));
    // Esc gives up another one.
    panel.header_action("new-file");
    panel.edit_key(ViewerKey::Escape);
    assert!(panel.view.pending().is_none() && !panel.wants_text());
    // The keyboard going away keeps a name typed (as ↵), gives up an empty or a taken one.
    panel.header_action("new-file");
    panel.text_input("kept.php");
    panel.focus_lost();
    assert!(root.join("kept.php").is_file(), "kept, as ↵");
    assert!(panel.view.pending().is_none());
    panel.header_action("new-file");
    panel.focus_lost();
    assert!(panel.view.pending().is_none(), "nothing typed: given up");
    panel.header_action("new-file");
    panel.text_input("index.php");
    panel.focus_lost();
    assert!(panel.view.pending().is_none(), "taken: given up, nothing made");
    kernel::scratch::remove_all(&root);
}

#[test]
fn the_header_locates_expands_collapses_and_hides() {
    let (root, mut panel) = project("header");
    let groups: Vec<u8> = panel.header().unwrap().iter().map(|b| b.group).collect();
    assert_eq!(groups, [0, 0, 1, 1, 2]);
    // Locate: the active file shown.
    let path = root.join("src/User.php");
    let line_of = |_: usize| 0;
    panel.update(&PanelContext {
        path: Some(&path),
        file: None,
        sigil: None,
        cursor: 0,
        line_of: &line_of,
        header: None,
        problems: &[],
    });
    panel.header_action("locate");
    assert_eq!(panel.selection(), Some(path));
    panel.header_action("collapse");
    assert_eq!(names(&mut panel)[1..], ["src", "index.php"]);
    assert_eq!(
        panel.header_action("hide"),
        Some(ToolPanelAction::View(ViewerAction::RunCommand(TOGGLE.into())))
    );
    kernel::scratch::remove_all(&root);
}

#[test]
fn a_right_click_or_the_keyboard_says_what_commands_act_on() {
    let (root, mut panel) = project("context");
    let src = row(&mut panel, "src");
    let context = panel.context_at(src).unwrap();
    assert_eq!(context.place, MenuPlace::TreeFolder);
    assert_eq!(context.path(), Some(root.join("src").as_path()));
    assert_eq!(context.targets[0].kind, workbench_model::kinds::FOLDER);
    // Selected: the keyboard's commands act on it too.
    assert_eq!(panel.context(), Some(context));
    let index = row(&mut panel, "index.php");
    assert_eq!(panel.context_at(index).unwrap().place, MenuPlace::TreeFile);
    // Under the rows (the empty room): what's selected; nothing selected, the root.
    let bounds = panel.view.bounds();
    let empty = Point::new(bounds.min_x() + 20.0, bounds.max_y() - 4.0);
    assert_eq!(panel.context_at(empty).unwrap().path(), Some(root.join("index.php").as_path()));
    panel.view.select(None);
    let context = panel.context_at(empty).unwrap();
    assert_eq!((context.place, context.path()), (MenuPlace::TreeFolder, Some(root.as_path())));
    // The project's own folder is its root (plan 108): its menu acts on the whole project.
    assert_eq!(context.targets[0].kind, workbench_model::kinds::ROOT);
    // While the search has the keyboard, no row is what they act on.
    panel.click(Point::new(60.0, 20.0));
    assert_eq!(panel.context(), None);
    kernel::scratch::remove_all(&root);
}

#[test]
fn an_entry_dragged_onto_a_folder_asks_to_move_it() {
    let (root, mut panel) = project("drag");
    let index = row(&mut panel, "index.php");
    panel.click(index);
    // A few pixels: not a drag yet.
    assert!(!panel.drag(Point::new(index.x + 2.0, index.y)));
    let src = row(&mut panel, "src");
    assert!(panel.drag(src));
    assert!(panel.release());
    assert_eq!(
        panel.take_action(),
        Some(ToolPanelAction::Move { from: root.join("index.php"), into: root.join("src") })
    );
    // Onto where it already is: nothing.
    let index = row(&mut panel, "index.php");
    panel.click(index);
    panel.drag(Point::new(index.x, index.y + 40.0));
    panel.release();
    assert_eq!(panel.take_action(), None);
    kernel::scratch::remove_all(&root);
}

#[test]
fn the_tree_s_keys_and_the_module_s_requests_reach_its_entries() {
    let (root, mut panel) = project("keys");
    // Nothing selected: the editor's commands stay the editor's.
    assert!(!panel.command("copy"));
    let index = row(&mut panel, "index.php");
    panel.click(index);
    panel.take_action();
    for (key, command) in [
        ("copy", "tree.copy"),
        ("cut", "tree.cut"),
        ("paste", "tree.paste"),
        ("delete", "tree.delete"),
    ] {
        assert!(panel.command(key));
        assert_eq!(
            panel.take_action(),
            Some(ToolPanelAction::View(ViewerAction::RunCommand(command.into())))
        );
    }
    // Delete and ⌫ (a Mac's "delete") on the rows: Delete…, which asks first.
    for key in [ViewerKey::Delete, ViewerKey::Backspace] {
        assert!(panel.edit_key(key));
        assert_eq!(
            panel.take_action(),
            Some(ToolPanelAction::View(ViewerAction::RunCommand("tree.delete".into())))
        );
    }
    // The module's commands: a new folder typed in the selected file's folder; an entry shown.
    panel.set_data(&EntriesRequest::NewEntry { is_dir: true });
    assert!(panel.view.pending().is_some_and(|p| p.is_dir) && panel.wants_text());
    panel.edit_key(ViewerKey::Escape);
    panel.set_data(&EntriesRequest::Reveal { path: root.join("src/User.php"), expand: false });
    assert_eq!(panel.selection(), Some(root.join("src/User.php")));
    kernel::scratch::remove_all(&root);
}

/// The panel follows the project's entries as they change (heard on the project's events,
/// applied on its next poll): a file made appears, one removed goes (its selection too);
/// the app's requests: Go to File's search, a folder shown open.
#[test]
fn the_panel_follows_the_disk_and_the_app_s_requests() {
    let (root, mut panel) = project("follow");
    let events = kernel::EventBus::new();
    let queries = panel.queries.clone();
    panel.set_data(&ProjectView {
        project: Some(kernel::ProjectId::new()),
        queries,
        events: events.clone(),
        indexing: false,
    });
    std::fs::write(root.join("new.php"), "").unwrap();
    events.publish(&workspace::events::EntriesChanged { paths: vec![root.join("new.php")] });
    assert!(panel.poll());
    assert!(names(&mut panel).contains(&"new.php".to_owned()));
    let new = row(&mut panel, "new.php");
    panel.click(new);
    std::fs::remove_file(root.join("new.php")).unwrap();
    events.publish(&workspace::events::EntriesChanged { paths: vec![root.join("new.php")] });
    assert!(panel.poll());
    assert!(!names(&mut panel).contains(&"new.php".to_owned()));
    assert_eq!(panel.selection(), None);
    assert!(!panel.poll(), "nothing new");
    // Go to File: the search has the keyboard; a folder revealed, opened.
    panel.set_data(&EntriesRequest::FocusSearch);
    assert!(panel.wants_text() && panel.keys == Keys::Search);
    panel.set_data(&EntriesRequest::Reveal { path: root.join("src"), expand: true });
    settled(&mut panel);
    assert!(names(&mut panel).contains(&"User.php".to_owned()));
    assert!(!panel.wants_text());
    kernel::scratch::remove_all(&root);
}

/// Many folders changed at once (a checkout): read on the listing's thread, put in the tree
/// at a later poll; meanwhile a small change waits its turn (never put over by the older
/// listing).
#[test]
fn many_changed_folders_are_read_in_the_background() {
    let (root, mut panel) = project("many");
    let events = kernel::EventBus::new();
    let queries = panel.queries.clone();
    panel.set_data(&ProjectView {
        project: Some(kernel::ProjectId::new()),
        queries,
        events: events.clone(),
        indexing: false,
    });
    let dirs: Vec<PathBuf> = (0..LIST_NOW + 2).map(|i| root.join(format!("d{i}"))).collect();
    for dir in &dirs {
        std::fs::create_dir_all(dir).unwrap();
    }
    // Shown (read once, open), then a file made in each.
    events.publish(&workspace::events::EntriesChanged { paths: dirs.clone() });
    assert!(panel.poll());
    for dir in &dirs {
        panel.set_data(&EntriesRequest::Reveal { path: dir.clone(), expand: true });
    }
    settled(&mut panel);
    let made: Vec<PathBuf> = dirs.iter().map(|d| d.join("new.php")).collect();
    for file in &made {
        std::fs::write(file, "").unwrap();
    }
    events.publish(&workspace::events::EntriesChanged { paths: made.clone() });
    panel.poll();
    kernel::eventually::surely("not put in the tree", std::time::Duration::from_secs(10), || {
        if !(names(&mut panel).iter().filter(|n| *n == "new.php").count() < made.len()) {
            return true;
        }
        panel.poll();
        false
    });
    assert_eq!(panel.in_flight, 0);
    kernel::scratch::remove_all(&root);
}

/// Many files made at once in one open folder (an app writing its data): one folder, still
/// read on the listing's thread, the poll not waiting for the disk.
#[test]
fn a_burst_in_one_folder_is_read_in_the_background() {
    let (root, mut panel) = project("burst");
    let events = kernel::EventBus::new();
    let queries = panel.queries.clone();
    panel.set_data(&ProjectView {
        project: Some(kernel::ProjectId::new()),
        queries,
        events: events.clone(),
        indexing: false,
    });
    let made: Vec<PathBuf> =
        (0..HEARD_NOW + 1).map(|i| root.join(format!("run-{i}.txt"))).collect();
    for file in &made {
        std::fs::write(file, "").unwrap();
    }
    events.publish(&workspace::events::EntriesChanged { paths: made.clone() });
    panel.poll();
    assert_eq!(panel.in_flight, 1, "handed to the listing's thread");
    kernel::eventually::surely("not put in the tree", std::time::Duration::from_secs(10), || {
        panel.poll();
        names(&mut panel).iter().filter(|n| n.starts_with("run-")).count() == made.len()
    });
    kernel::scratch::remove_all(&root);
}

/// Typing while the tree's rows have the keyboard starts its search (what it held
/// replaced); a space alone doesn't, nor does typing while a field has the keys.
#[test]
fn typing_on_the_rows_starts_the_search() {
    let (root, mut panel) = project("type-search");
    assert_eq!(panel.keys, Keys::Tree);
    assert!(!panel.text_on_rows(" "), "a space alone");
    assert!(panel.text_on_rows("u"));
    assert!(panel.wants_text() && panel.keys == Keys::Search);
    assert!(panel.text_input("s"));
    assert_eq!(panel.search.query(), "us");
    assert!(!panel.text_on_rows("x"), "the field has the keys: its text_input takes it");
    panel.keys = Keys::Tree;
    assert!(panel.text_on_rows("m"));
    assert_eq!(panel.search.query(), "m", "a new search");
    kernel::scratch::remove_all(&root);
}

/// The search is the app's search field: typed into, ⌘A selects it, a drag from a press
/// selects, its × empties it (no results, the keys kept); a new entry takes the panel's one
/// focus, the search's caret gone.
#[test]
fn the_search_is_the_apps_search_field_with_the_panels_focus() {
    let (root, mut panel) = project("search-field");
    let paint = |panel: &mut ProjectPanel| {
        let (mut text, mut scene) = (text_layout::TextSystem::new(), render_api::Scene::default());
        let (icons, palette) = (icons::Icons::builtin(), Palette::dark());
        panel.search.paint_field(
            true,
            Painter { text: &mut text, scene: &mut scene, palette: &palette, icons: &icons },
        );
    };
    panel.press(Point::new(60.0, 20.0), 1);
    assert!(!panel.release(), "a press without a drag changes nothing");
    assert_eq!(panel.keys, Keys::Search);
    assert!(panel.text_input("user"));
    assert!(panel.search.is_active());
    assert!(panel.command("select_all"));
    assert_eq!(panel.selected_text().as_deref(), Some("user"));
    assert!(panel.command("cut"));
    assert!(!panel.search.is_active(), "cut: emptied, the search with it");
    assert!(panel.command("undo"));
    assert_eq!(panel.search.query(), "user");
    paint(&mut panel);
    let field = panel.search.field.area();
    let clear = Point::new(field.max_x() - 17.0, field.min_y() + field.size.height / 2.0);
    assert!(panel.clickable(clear), "× is a hand");
    assert_eq!(panel.cursor_at(Point::new(60.0, 20.0)), Some(ViewerCursor::Text));
    panel.press(clear, 1);
    assert_eq!(panel.search.query(), "", "× empties it");
    assert!(!panel.search.is_active());
    assert_eq!(panel.keys, Keys::Search, "the keys kept");
    // A new entry: the panel's one focus goes to its name.
    assert!(panel.text_input("x"));
    assert!(panel.new_entry(false));
    assert_eq!(panel.keys, Keys::NewEntry, "the search has no caret now");
    assert!(panel.text_input("n"));
    assert_eq!(panel.search.query(), "", "typing reaches the name, not the search");
    kernel::scratch::remove_all(&root);
}

/// A folder clicked twice before it's read stays closed (the second click closes it); read,
/// it opens on the next click at once.
#[test]
fn a_second_click_before_the_folder_is_read_closes_it() {
    let (root, mut panel) = project("twice");
    let src = row(&mut panel, "src");
    panel.click(src);
    let src = row(&mut panel, "src");
    panel.click(src);
    settled(&mut panel);
    assert!(!names(&mut panel).contains(&"User.php".to_owned()), "left closed");
    let src = row(&mut panel, "src");
    panel.click(src);
    assert_eq!(panel.in_flight, 0, "read before: opened at once");
    assert!(names(&mut panel).contains(&"User.php".to_owned()));
    kernel::scratch::remove_all(&root);
}

/// "Reload from Disk" on a folder: a file deleted behind the watcher's back goes from it
/// (and from a folder open under it), the rest stays.
#[test]
fn reload_from_disk_drops_what_was_deleted() {
    let (root, mut panel) = project("read-again-gone");
    std::fs::create_dir_all(root.join("src/deep")).unwrap();
    std::fs::write(root.join("src/Gone.php"), "<?php\n").unwrap();
    std::fs::write(root.join("src/deep/Old.php"), "<?php\n").unwrap();
    assert!(panel.reveal(&root.join("src/deep/Old.php")), "its folders opened");
    settled(&mut panel);
    let opened = names(&mut panel);
    assert!(opened.contains(&"Old.php".to_owned()), "{opened:?}");
    std::fs::remove_file(root.join("src/Gone.php")).unwrap();
    std::fs::remove_file(root.join("src/deep/Old.php")).unwrap();
    assert!(names(&mut panel).contains(&"Gone.php".to_owned()), "nothing told the tree");
    panel.request(&EntriesRequest::ReadAgain { path: root.join("src") });
    settled(&mut panel);
    let shown = names(&mut panel);
    assert!(!shown.contains(&"Gone.php".to_owned()), "{shown:?}");
    assert!(!shown.contains(&"Old.php".to_owned()), "{shown:?}");
    assert!(shown.contains(&"User.php".to_owned()), "{shown:?}");
    kernel::scratch::remove_all(&root);
}

/// "Reload from Disk": what the watcher missed (a file made behind its back) shows, read on
/// the listing's thread; the folders open stay open.
#[test]
fn reload_from_disk_shows_what_was_missed_and_keeps_whats_open() {
    let (root, mut panel) = project("read-again");
    let src = row(&mut panel, "src");
    panel.click(src);
    settled(&mut panel);
    std::fs::write(root.join("src/Missed.php"), "<?php\n").unwrap();
    std::fs::write(root.join("missed.txt"), "").unwrap();
    assert!(!names(&mut panel).contains(&"Missed.php".to_owned()), "nothing told the tree");
    panel.request(&EntriesRequest::ReadAgain { path: root.clone() });
    assert!(panel.in_flight > 0, "read in the background, not here");
    settled(&mut panel);
    let shown = names(&mut panel);
    assert!(shown.contains(&"Missed.php".to_owned()), "{shown:?}");
    assert!(shown.contains(&"missed.txt".to_owned()), "{shown:?}");
    assert!(shown.contains(&"User.php".to_owned()), "src still open: {shown:?}");
    kernel::scratch::remove_all(&root);
}
