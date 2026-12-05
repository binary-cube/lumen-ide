use std::sync::Arc;

use ui_components::{TextEditing as _, Viewer as _, ViewerKey};

use super::*;
use crate::sources::SourcesRequest;
use crate::sources::form::Field;
use crate::sources::tests::{project, source};

/// What's chosen: a folder's name or a source's.
fn chosen(view: &SourcesView) -> String {
    let editor = view.editor().unwrap();
    if let Some(id) = editor.selected_folder {
        return format!("folder {}", editor.folder(id).unwrap().name);
    }
    editor.selected.map_or(String::new(), |i| editor.entries[i].source.name.clone())
}

/// The list moves as every tree: ↑ ↓ through folders and sources (a folder isn't skipped),
/// ← up to the folder then closing it, → opening it then going in; with the filter's keys
/// too while it's empty, ← → its caret's once something is typed.
#[test]
fn the_list_moves_as_every_tree() {
    let p = project("tree-keys");
    let mut shop = source("db");
    shop.name = "shop".into();
    p.sessions.catalog().add(shop.clone()).unwrap();
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    assert!(view.command("ds:top-folder:project"));
    view.type_text("prod");
    let folder = view.editor().unwrap().selected_folder.unwrap();
    assert!(view.command(&format!("ds:source-move:{}:{folder}", shop.id)));
    view.focus = Some(Field::Filter);
    assert!(view.edit_key(ViewerKey::Home));
    assert_eq!(chosen(&view), "folder prod", "the first row: the folder");
    assert!(view.edit_key(ViewerKey::Down));
    assert_eq!(chosen(&view), "shop", "into it");
    assert!(view.edit_key(ViewerKey::Up));
    assert_eq!(chosen(&view), "folder prod", "back up: the parent isn't skipped");
    assert!(view.edit_key(ViewerKey::Down));
    assert!(view.edit_key(ViewerKey::Left));
    assert_eq!(chosen(&view), "folder prod", "← from a source: its folder");
    assert!(view.edit_key(ViewerKey::Left), "← on an open folder: closed");
    assert!(view.edit_key(ViewerKey::Down), "at the end: still the list's");
    assert_eq!(chosen(&view), "folder prod", "closed: its source isn't shown");
    assert_eq!(view.focus(), Some(&Field::Filter), "the keys didn't go on to the form");
    assert!(view.edit_key(ViewerKey::Home));
    assert!(view.edit_key(ViewerKey::Right), "→ on a closed folder: opened");
    assert!(view.edit_key(ViewerKey::Right), "→ on an open folder: in");
    assert_eq!(chosen(&view), "shop");
    assert_eq!(view.focus(), Some(&Field::Filter), "the filter keeps the keys");
    // Typed in the filter: ← → move its caret, the list stays.
    view.type_text("sh");
    let before = chosen(&view);
    assert!(view.edit_key(ViewerKey::Left));
    assert_eq!(chosen(&view), before, "its caret's");
    kernel::scratch::remove_all(&p.dir);
}
