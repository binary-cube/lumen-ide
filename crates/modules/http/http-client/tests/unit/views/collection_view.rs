//! A collection's tab: its tree beside the editor of the request chosen.

use super::*;

#[test]
fn a_collection_s_tab_shows_its_tree_and_nothing_open_at_first() {
    let mut view = CollectionView::default();
    view.set_data(&CollectionData {
        queries: None,
        project: None,
        collection: "http/users".into(),
        select: None,
    });
    assert_eq!(view.tree.as_ref().map(RequestTree::within), Some("http/users"));
    assert!(view.editor.is_none(), "nothing opened by itself");
    // Opened again for another collection: its own tree.
    view.set_data(&CollectionData {
        queries: None,
        project: None,
        collection: "http/orders".into(),
        select: None,
    });
    assert_eq!(view.tree.as_ref().map(RequestTree::within), Some("http/orders"));
}

/// The tab takes the whole keyboard (the app's one-key shortcuts stay away): its editing keys
/// still reach a name typed in the tree — ⌫ erases, ↵ settles it, Esc gives it up.
#[test]
fn a_name_typed_in_the_tab_s_tree_takes_its_keys() {
    use ui_components::{KeyPress, PressedKey};
    let press = |key| KeyPress { key, shift: false, ctrl: false, alt: false };
    let mut view = CollectionView::default();
    view.set_data(&CollectionData {
        queries: None,
        project: None,
        collection: "http/users".into(),
        select: None,
    });
    view.tree.as_mut().unwrap().new_collection(None);
    assert!(view.takes_keyboard() && view.wants_text());
    assert!(view.text_input("a/bx"));
    assert!(view.key_press(press(PressedKey::Backspace)));
    let typed = |view: &CollectionView| {
        let tree = view.tree.as_ref().unwrap();
        tree.naming.as_ref().and(tree.tree.0.list().field()).map(|i| i.text().to_owned())
    };
    assert_eq!(typed(&view).as_deref(), Some("a/b"));
    // Space comes as a key press: typed into the name.
    assert!(view.key_press(press(PressedKey::Char(' '))));
    assert_eq!(typed(&view).as_deref(), Some("a/b "));
    assert!(view.key_press(press(PressedKey::Backspace)));
    assert!(view.key_press(press(PressedKey::Enter)));
    let error = view.tree.as_ref().unwrap().tree.0.list().edit_error().is_some();
    assert!(error, "↵ reached it: not a name, asked again");
    assert!(view.key_press(press(PressedKey::Escape)));
    assert!(typed(&view).is_none(), "Esc gave it up");
    assert!(!view.key_press(press(PressedKey::Char('x'))), "a character is typed text, not a key");
}

/// Its parts take the input: the keys are the tree's at first, a press on the editor's side
/// gives them to it (the tree's search stops), the separator is held and dragged (the keys
/// stay where they were), a press on the tree gives them back.
#[test]
fn its_sides_take_the_keys_and_the_separator_is_dragged() {
    let mut view = CollectionView::default();
    view.set_data(&CollectionData {
        queries: None,
        project: None,
        collection: "http/users".into(),
        select: None,
    });
    // As last drawn: the tree, the separator, the editor's side.
    view.width = 300.0;
    view.left = Rect::new((0.0, 0.0), (300.0, 400.0));
    view.right = Rect::new((303.0, 0.0), (500.0, 400.0));
    let mut splitter = Splitter::new(SplitterStyle::default(), Orientation::Vertical);
    splitter.set_bounds(Rect::new((297.0, 0.0), (6.0, 400.0)), 1.0);
    view.splitter = Some(splitter);
    let mods = PressMods::default();
    assert!(view.text_input("us"), "typed into the tree's search");
    assert!(view.wants_text());
    view.pointer_down(Point::new(500.0, 200.0), 1, mods);
    view.release();
    assert!(view.editor_has_keys());
    assert!(!view.tree.as_ref().unwrap().wants_text(), "the tree's search stopped");
    let on_line = Point::new(300.0, 50.0);
    view.hover(on_line);
    assert_eq!(view.cursor_at(on_line), Some(ViewerCursor::ResizeHorizontal));
    view.pointer_down(on_line, 1, mods);
    assert!(view.drag(Point::new(360.0, 50.0)));
    view.release();
    assert!(view.width > 300.0, "the tree wider: {}", view.width);
    assert!(view.editor_has_keys(), "the separator left the keys where they were");
    view.pointer_down(Point::new(100.0, 300.0), 1, mods);
    view.release();
    assert!(!view.editor_has_keys());
}

/// F2 (or ⇧F6) renames the tree's chosen row while its rows have the keys: not with ⌃ / ⌥,
/// not from its search.
#[test]
fn f2_renames_the_chosen_row() {
    use ui_components::{KeyPress, PressedKey};
    let press = |key, (shift, ctrl)| KeyPress { key, shift, ctrl, alt: false };
    let mut view = CollectionView::default();
    view.set_data(&CollectionData {
        queries: None,
        project: None,
        collection: "http/users".into(),
        select: None,
    });
    let tree = view.tree.as_mut().unwrap();
    tree.listed(crate::collections::Listing {
        files: Vec::new(),
        folders: vec!["http/users".into(), "http/users/admin".into()],
    });
    tree.edit_key(ViewerKey::Down, KeyReach::default());
    let naming = |view: &CollectionView| view.tree.as_ref().unwrap().naming.clone();
    assert!(!view.key_press(press(PressedKey::F(2), (false, true))), "⌃F2 is another key");
    assert!(view.key_press(press(PressedKey::F(2), (false, false))));
    use crate::views::request_tree::Naming;
    assert_eq!(naming(&view), Some(Naming::Rename { path: "http/users/admin".into() }));
    assert!(view.key_press(press(PressedKey::Escape, (false, false))));
    assert!(view.key_press(press(PressedKey::F(6), (true, false))), "⇧F6 too");
    assert!(view.key_press(press(PressedKey::Escape, (false, false))));
    assert!(view.text_input("adm"), "typed in its search");
    assert!(!view.key_press(press(PressedKey::F(2), (false, false))), "not from the search");
    assert!(naming(&view).is_none());
    // F2 with nothing focused: the tree takes the keys (what's typed goes to the name).
    view.tree.as_mut().unwrap().focus_lost();
    view.controls = ui_components::control::Controls::default();
    assert!(view.key_press(press(PressedKey::F(2), (false, false))));
    assert_eq!(view.controls.focused(), Some(TREE_SIDE));
}

/// A write of the tree to the editor's file waits for the editor's change to be written
/// (one write of a file at a time); another file's goes at once.
#[test]
fn the_tree_s_write_waits_for_the_editor_s() {
    let file = std::path::PathBuf::from("/project/http/users/users.http");
    let mut editor = RequestEditor::default();
    editor.edited(http_requests::draft::Draft::new("changed"));
    assert!(editor.unsaved());
    let mut view = CollectionView { editor: Some((file.clone(), 0, editor)), ..Default::default() };
    let write = || ViewerAction::WithHost(WithHost::once(|_| {}));
    view.held.push_back((vec![file.clone()], write()));
    view.release_held();
    assert!(view.action.is_none() && view.held.len() == 1, "held while the editor's waits");
    view.held.clear();
    view.held.push_back((vec!["/project/other.http".into()], write()));
    view.release_held();
    assert!(view.action.is_some() && view.held.is_empty(), "another file's at once");
    // The editor's written (here: gone): the one held goes.
    view.action = None;
    view.held.push_back((vec![file], ViewerAction::WithHost(WithHost::once(|_| {}))));
    view.editor = None;
    view.release_held();
    assert!(view.action.is_some() && view.held.is_empty());
}

/// A rename chosen from the tree's menu while the editor has the keys (a request was opened)
/// gives them to the tree: what's typed goes into the name.
#[test]
fn a_rename_from_the_menu_takes_the_keys_from_the_editor() {
    let mut view = CollectionView::default();
    view.set_data(&CollectionData {
        queries: None,
        project: None,
        collection: "http/users".into(),
        select: None,
    });
    view.tree.as_mut().unwrap().listed(crate::collections::Listing {
        files: Vec::new(),
        folders: vec!["http/users".into(), "http/users/admin".into()],
    });
    view.left = Rect::new((0.0, 0.0), (300.0, 500.0));
    view.right = Rect::new((300.0, 0.0), (600.0, 500.0));
    view.editor = Some(("/p/users.http".into(), 0, RequestEditor::default()));
    view.give_editor_keys();
    assert!(view.editor_has_keys());
    view.tree.as_mut().unwrap().menu_row = Some(0);
    view.tree_menu = true;
    assert!(view.command("row-rename"));
    assert!(!view.editor_has_keys(), "the tree has the keys");
    assert!(view.wants_text() && view.text_input("x y"));
    let tree = view.tree.as_ref().unwrap();
    let typed = tree.tree.0.list().field().map(|f| f.text().to_owned());
    assert_eq!(typed.as_deref(), Some("x y"));
}

/// An action never goes over one not yet taken: it waits its turn.
#[test]
fn an_action_waits_for_the_one_before() {
    let mut view = CollectionView::default();
    let action = || ViewerAction::WithHost(WithHost::once(|_| {}));
    view.act(action());
    assert!(view.action.is_some() && view.held.is_empty());
    view.act(action());
    assert_eq!(view.held.len(), 1, "waiting");
    assert!(view.action.take().is_some());
    view.release_held();
    assert!(view.action.is_some() && view.held.is_empty(), "its turn");
}

/// A request clicked in the tree is shown beside it, the keys left in the tree (its arrows
/// go on); one chosen with ↵ gives them to the editor, in its URL field.
#[test]
fn a_request_clicked_leaves_the_keys_in_the_tree() {
    use crate::views::request_tree::{Opened, TreeAction};
    let mut view = CollectionView::default();
    view.set_data(&CollectionData {
        queries: None,
        project: None,
        collection: "http/users".into(),
        select: None,
    });
    let opened = |index, keys| Opened {
        file: "/p/http/users/users.http".into(),
        index,
        label: "a".into(),
        collection: "http/users".into(),
        keys,
    };
    view.give_tree_keys();
    view.tree.as_mut().unwrap().asked(TreeAction::Open(opened(0, false)));
    view.take_tree();
    assert!(view.editor.is_some(), "shown beside");
    assert_eq!(view.controls.focused(), Some(TREE_SIDE), "the keys stay in the tree");
    view.tree.as_mut().unwrap().asked(TreeAction::Open(opened(1, true)));
    view.take_tree();
    assert!(view.editor_has_keys());
    let focused = view.editor.as_ref().and_then(|(_, _, e)| e.focused());
    assert_eq!(focused, Some(crate::views::editor::Focus::Url), "typed into its URL");
    let chooses = view.editor.as_ref().is_some_and(|(_, _, e)| e.chooses_url());
    assert!(chooses, "its text chosen once it's read: typing replaces it");
    // Asked from outside: edited the same way.
    view.give_tree_keys();
    view.set_data(&CollectionData {
        queries: None,
        project: None,
        collection: "http/users".into(),
        select: Some(("/p/http/users/users.http".into(), 2)),
    });
    assert!(view.editor_has_keys(), "a request asked from outside is edited");
}
