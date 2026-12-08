use super::*;
use crate::views::bar::tests::{bar, editor};
use notes_domain::NotesStore as _;
use ui_components::editor_toolbar::EditorToolbar as _;

#[test]
fn a_format_pressed_edits_the_text() {
    let (mut bar, _runner, _disk) = bar();
    bar.sync_editor(&editor("a word", 2..6));
    let action = bar.press(Tool::Format(Format::Bold), kernel::Rect::default());
    assert!(matches!(action, Some(ToolbarAction::View(ViewerAction::WithHost(_)))));
    bar.editor = None;
    assert!(
        bar.press(Tool::Format(Format::Bold), kernel::Rect::default()).is_none(),
        "no text yet"
    );
}

#[test]
fn the_references_are_the_other_pages() {
    let (bar, _runner, _disk) = bar();
    let (rows, _) = bar.references();
    assert_eq!(rows.len(), 1, "not the page itself");
    assert_eq!(rows[0].1.label, "Other");
    assert!(rows[0].0.starts_with("ref:") && rows[0].0.ends_with("/pages/index.md"));
}

#[test]
fn a_reference_is_a_relative_link() {
    let (mut bar, _runner, _disk) = bar();
    bar.sync_editor(&editor("see ", 4..4));
    let (rows, _) = bar.references();
    let target = rows[0].0.strip_prefix("ref:").unwrap().to_owned();
    assert_eq!(bar.reference_label(&target), "Other");
    bar.link_reference(&target);
    assert!(bar.action.is_some());
}

#[test]
fn attachments_come_back_as_links_at_the_cursor() {
    let (mut bar, runner, disk) = bar();
    bar.sync_editor(&editor("text", 4..4));
    bar.attach(vec![Attachment::File("/x/pic.png".into())]);
    crate::application::tests::settle(&bar.live, &runner);
    bar.poll();
    assert!(matches!(bar.take_action(), Some(ToolbarAction::View(ViewerAction::WithHost(_)))));
    assert_eq!(disk.notes.lock().unwrap()[&bar.note].attachments, vec!["pic.png"]);
    assert!(bar.waiting.is_empty());
}

#[test]
fn a_page_made_from_the_selection_is_named_after_its_first_line() {
    assert_eq!(page_name_of("\n## Setup steps\nmore"), "Setup steps");
    assert_eq!(page_name_of("   "), t("notes.page"));
}

#[test]
fn the_pages_list_offers_a_new_page_and_the_selection_moved() {
    let (mut bar, _runner, _disk) = bar();
    bar.sync_editor(&editor("abc", 0..3));
    let (rows, chosen) = bar.pages_list();
    assert_eq!(chosen, Some(0));
    let ids: Vec<&str> = rows.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, vec!["page:index.md", "note-bar.new-page", "note-bar.extract"]);
}

#[test]
fn files_pasted_into_the_page_are_attached() {
    let (mut bar, _runner, _disk) = bar();
    bar.sync_editor(&editor("text", 4..4));
    let action = bar.paste_files();
    assert!(matches!(action, Some(ToolbarAction::View(ViewerAction::WithHost(_)))));
    assert!(bar.waiting.values().any(|t| matches!(t, Then::LinkAttachments)));
}

#[test]
fn a_pasted_image_is_named_by_its_own_uuid() {
    let (a, b) = (pasted_name(), pasted_name());
    assert_ne!(a, b);
    let id = a.strip_suffix(".png").and_then(|s| s.rsplit_once('-').map(|_| s)).unwrap();
    let uuid = &id[id.len() - 36..];
    assert!(kernel::id::parse_uuid(uuid).is_some(), "{a}");
    // The name stays as written when attached (nothing cut from it).
    assert_eq!(notes_domain::names::file_name(&a, "file"), a);
}

#[test]
fn notes_files_dropped_on_the_page_are_linked_where_they_fell() {
    let (mut bar, _runner, disk) = bar();
    let live = bar.live.clone();
    let other = crate::views::panel::tests::note_titled(&live, "Other");
    let mine = disk.attachment_file(bar.note, "a b.png");
    let page = disk.page_file(other, "index.md");
    let links = bar.dropped_links(&[mine, page, PathBuf::from("/elsewhere/x.txt")]);
    assert_eq!(
        links,
        vec![
            "![a b.png](../attachments/a%20b.png)".to_owned(),
            format!("[Other](../../{other}/pages/index.md)"),
        ],
        "the outside file isn't taken"
    );
    bar.sync_editor(&editor("one two", 0..0));
    let file = disk.attachment_file(bar.note, "z.zip");
    assert!(bar.drop_files((vec![file], 3)).is_some());
    assert!(bar.drop_files((vec![PathBuf::from("/elsewhere/x.txt")], 3)).is_none());
}
