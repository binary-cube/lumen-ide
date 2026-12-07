use super::*;
use crate::panel::Keys;
use crate::panel::tests::{names, project, row, settled};
use ui_components::{KeyReach, ToolPanel, ToolPanelAction};

fn key(panel: &mut ProjectPanel, key: ViewerKey) -> bool {
    panel.edit_key_with(key, KeyReach::default())
}

/// The rows under the project's own (its root's row first).
fn shown(panel: &mut ProjectPanel) -> Vec<String> {
    names(panel).split_off(1)
}

fn chosen(panel: &mut ProjectPanel) -> String {
    let tree = panel.tree.as_ref().unwrap();
    panel.view.selected().map(|id| tree.name(id).to_owned()).unwrap_or_default()
}

/// The rows move with the keys once clicked: ↓ ↑ Home End, → opens a folder and goes into
/// it, ← goes up to it and closes it, ↵ opens a file into the editor; a field open (a new
/// entry) keeps the keys, the rows under it don't move.
#[test]
fn the_rows_move_with_the_keys() {
    let (root, mut panel) = project("row-keys");
    let scratch = kernel::Scratch::adopt(root);
    settled(&mut panel);
    assert_eq!(shown(&mut panel), ["src", "index.php"]);
    let at = row(&mut panel, "src");
    let _ = panel.click(at);
    settled(&mut panel);
    assert_eq!(shown(&mut panel), ["src", "User.php", "index.php"], "a click opens it");
    assert_eq!(chosen(&mut panel), "src");
    // ← closes it, → opens it again, → again goes into it.
    assert!(key(&mut panel, ViewerKey::Left));
    assert_eq!(shown(&mut panel), ["src", "index.php"]);
    assert!(key(&mut panel, ViewerKey::Right));
    settled(&mut panel);
    assert_eq!(shown(&mut panel), ["src", "User.php", "index.php"]);
    assert!(key(&mut panel, ViewerKey::Right));
    assert_eq!(chosen(&mut panel), "User.php");
    // ← from a file: up to its folder.
    assert!(key(&mut panel, ViewerKey::Left));
    assert_eq!(chosen(&mut panel), "src");
    assert!(key(&mut panel, ViewerKey::End));
    assert_eq!(chosen(&mut panel), "index.php");
    assert!(key(&mut panel, ViewerKey::Down), "at the bottom: taken, nothing moves");
    assert_eq!(chosen(&mut panel), "index.php");
    assert!(key(&mut panel, ViewerKey::Up));
    assert_eq!(chosen(&mut panel), "User.php");
    assert!(key(&mut panel, ViewerKey::Home));
    let top = names(&mut panel)[0].clone();
    assert_eq!(chosen(&mut panel), top, "the first row: the project's own");
    // ↵ on a file: it opens in the editor.
    assert!(key(&mut panel, ViewerKey::End));
    assert!(key(&mut panel, ViewerKey::Enter));
    let opened = panel.take_action();
    assert!(
        matches!(&opened, Some(ToolPanelAction::View(ui_components::ViewerAction::OpenFile { path, .. })) if path.ends_with("index.php")),
        "{opened:?}"
    );
    // A new entry's field open: ← → are the field's, the rows stay.
    let tree = panel.tree.as_mut().unwrap();
    let src = tree.visible_rows()[1].id;
    panel.view.begin_new(src, false, tree);
    panel.keys = Keys::NewEntry;
    let before = chosen(&mut panel);
    let _ = key(&mut panel, ViewerKey::Up);
    let _ = key(&mut panel, ViewerKey::Left);
    assert_eq!(chosen(&mut panel), before, "the rows under the field don't move");
    assert_eq!(shown(&mut panel), ["src", "User.php", "index.php"]);
    drop(scratch);
}

/// A folder still being read: → again doesn't take the opening back (as a second click
/// would), ← does; ↵ on a file gives the keyboard to the editor; a selection hidden in a
/// folder closed since goes on from that folder.
#[test]
fn a_folder_being_read_and_a_hidden_selection() {
    let (root, mut panel) = project("keys-reading");
    let scratch = kernel::Scratch::adopt(root);
    settled(&mut panel);
    assert!(key(&mut panel, ViewerKey::Home));
    assert!(key(&mut panel, ViewerKey::Down));
    assert_eq!(chosen(&mut panel), "src");
    // → twice before it's read: opened once.
    assert!(key(&mut panel, ViewerKey::Right));
    assert!(key(&mut panel, ViewerKey::Right), "being read: taken, nothing asked again");
    settled(&mut panel);
    assert_eq!(shown(&mut panel), ["src", "User.php", "index.php"]);
    // ↵ on a file: opened, the keyboard handed to it.
    assert!(key(&mut panel, ViewerKey::Right));
    assert_eq!(chosen(&mut panel), "User.php");
    assert!(key(&mut panel, ViewerKey::Enter));
    assert!(panel.take_action().is_some());
    assert!(!panel.keeps_keyboard(), "the editor gets the keys");
    // Its folder closed with the file still chosen: ↓ goes on from the folder.
    let tree = panel.tree.as_mut().unwrap();
    let src = tree.visible_rows()[1].id;
    panel.toggle_dir(src);
    assert_eq!(shown(&mut panel), ["src", "index.php"]);
    assert_eq!(chosen(&mut panel), "User.php", "still chosen, hidden");
    assert!(key(&mut panel, ViewerKey::Down));
    assert_eq!(chosen(&mut panel), "index.php", "from its folder, not the top");
    drop(scratch);
}

/// → then ← on a folder never read: the opening is taken back, it stays closed when its
/// listing comes.
#[test]
fn left_takes_back_an_opening_on_its_way() {
    let (root, mut panel) = project("keys-take-back");
    let scratch = kernel::Scratch::adopt(root);
    settled(&mut panel);
    assert!(key(&mut panel, ViewerKey::Home));
    assert!(key(&mut panel, ViewerKey::Down));
    assert_eq!(chosen(&mut panel), "src");
    assert!(key(&mut panel, ViewerKey::Right));
    assert_eq!(shown(&mut panel), ["src", "index.php"], "being read");
    assert!(key(&mut panel, ViewerKey::Left));
    assert_eq!(chosen(&mut panel), "src", "it stays chosen");
    settled(&mut panel);
    assert_eq!(shown(&mut panel), ["src", "index.php"], "taken back: closed");
    drop(scratch);
}

/// Tab goes from the rows to the search and back; a new entry's name keeps it.
#[test]
fn tab_goes_between_the_search_and_the_rows() {
    let (root, mut panel) = project("keys-tab");
    let scratch = kernel::Scratch::adopt(root);
    assert_eq!(panel.keys, Keys::Tree);
    assert!(key(&mut panel, ViewerKey::Tab));
    assert_eq!(panel.keys, Keys::Search, "to the search");
    assert!(key(&mut panel, ViewerKey::Tab));
    assert_eq!(panel.keys, Keys::Tree, "back to the rows");
    // Something searched: its results over the tree, Tab stays the search's.
    assert!(panel.text_on_rows("u"));
    assert!(panel.search.is_active());
    let _ = key(&mut panel, ViewerKey::Tab);
    assert_eq!(panel.keys, Keys::Search, "never to the tree under the results");
    panel.search.field.set_text("");
    panel.refresh_search();
    panel.keys = Keys::Tree;
    settled(&mut panel);
    let tree = panel.tree.as_mut().unwrap();
    let src = tree.visible_rows()[1].id;
    panel.view.begin_new(src, false, tree);
    panel.keys = Keys::NewEntry;
    let _ = key(&mut panel, ViewerKey::Tab);
    assert_eq!(panel.keys, Keys::NewEntry, "a name typed keeps the keys");
    drop(scratch);
}

/// A file chosen with the keys is shown at once (in its group's provisional tab, the keys
/// kept here); keys coming fast show only the last file once they stop; a folder, nothing.
#[test]
fn a_file_rested_on_is_browsed() {
    let (root, mut panel) = project("keys-rest");
    let scratch = kernel::Scratch::adopt(root.clone());
    settled(&mut panel);
    let clock = kernel::time::TestClock::stopped();
    let rest = ui_components::list_view::REST_AFTER;
    let glance = |name: &str| {
        let asked = workbench_model::FileOpening::of(root.join(name)).glance();
        Some(ToolPanelAction::View(ui_components::ViewerAction::Open(asked)))
    };
    assert!(key(&mut panel, ViewerKey::End));
    assert_eq!(chosen(&mut panel), "index.php");
    panel.poll();
    assert_eq!(panel.take_action(), glance("index.php"), "one key: at once");
    assert!(panel.keeps_keyboard(), "the keys stay in the tree");
    panel.poll();
    assert!(panel.take_action().is_none(), "once");
    // A folder: nothing shown.
    clock.advance(rest);
    assert!(key(&mut panel, ViewerKey::Up));
    assert_eq!(chosen(&mut panel), "src");
    clock.advance(rest);
    panel.poll();
    assert!(panel.take_action().is_none());
    // Fast keys: the last file, once they stop.
    assert!(key(&mut panel, ViewerKey::Down));
    panel.poll();
    let _ = panel.take_action();
    assert!(key(&mut panel, ViewerKey::Up));
    assert!(key(&mut panel, ViewerKey::Down));
    panel.poll();
    assert!(panel.take_action().is_none(), "keys coming fast: not yet");
    assert_eq!(panel.frame_deadline(), Some(kernel::time::now() + rest), "a frame then");
    clock.advance(rest);
    panel.poll();
    assert_eq!(panel.take_action(), glance("index.php"));
    drop(scratch);
}
