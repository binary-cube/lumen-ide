use super::*;
use crate::panel::tests::{at, listed, session};
use ui_components::{KeyReach, ToolPanel, ToolPanelAction, ViewerAction};

fn key(panel: &mut SessionsPanel, key: ViewerKey) -> bool {
    panel.edit_key_with(key, KeyReach::default())
}

/// A row clicked gives the list the keys: ↓ ↑ Home End move the chosen row, ↵ continues the
/// session in its terminal (which then has the keyboard), letters start the search; the
/// keyboard gone elsewhere, the rows take no key.
#[test]
fn the_sessions_move_with_the_keys() {
    let mut panel = listed(vec![session("a", 3), session("b", 2), session("c", 1)]);
    let row = at(&mut panel, 1);
    assert!(panel.click(row).is_none());
    assert!(panel.release());
    let _ = panel.take_action();
    assert_eq!(panel.chosen_row(), Some(1));
    assert!(key(&mut panel, ViewerKey::Down));
    assert_eq!(panel.chosen_row(), Some(2));
    assert!(key(&mut panel, ViewerKey::Down), "at the bottom: taken, nothing moves");
    assert!(key(&mut panel, ViewerKey::Home));
    assert_eq!(panel.chosen_row(), Some(0));
    assert!(key(&mut panel, ViewerKey::End));
    // ↵: session "c" continued in its terminal, the keyboard handed to it.
    assert!(key(&mut panel, ViewerKey::Enter));
    let asked = match panel.take_action() {
        Some(ToolPanelAction::View(ViewerAction::Ask(asked))) => format!("{asked:?}"),
        other => panic!("not a request: {other:?}"),
    };
    assert!(asked.contains("--resume") && asked.contains("\"c\""), "{asked}");
    assert!(!panel.keeps_keyboard(), "its terminal takes the keys");
    // Letters on the rows: the search, going on from what's searched.
    assert!(panel.text_on_rows("ses"));
    assert_eq!(panel.query.text(), "ses");
    panel.focus_lost();
    let row = at(&mut panel, 0);
    assert!(panel.click(row).is_none());
    assert!(panel.text_on_rows("s"));
    assert_eq!(panel.query.text(), "sess", "kept, the letter at its end");
    // The keyboard elsewhere (the app says so at its paint): the row chosen in grey.
    let cursor = panel.tree.0.list_mut().cursor_mut();
    cursor.follow_focus(false);
    let id = cursor.chosen().cloned().expect("a row chosen");
    assert!(cursor.highlight(&id).is_some_and(|h| h.inactive));
}

/// The row chosen is a session, not a place: a newer one coming in above it, it stays on the
/// same session (↵ continues that one).
#[test]
fn the_row_chosen_follows_its_session() {
    let mut panel = listed(vec![session("a", 3), session("b", 2)]);
    let row = at(&mut panel, 1);
    assert!(panel.click(row).is_none());
    assert!(panel.release());
    let _ = panel.take_action();
    assert_eq!(panel.chosen_row(), Some(1), "b");
    // Read again: a newer session first.
    panel.sessions = vec![session("n", 9), session("a", 3), session("b", 2)];
    panel.shown_for = None;
    panel.filter();
    crate::panel::tests::rows_drawn(&mut panel);
    assert_eq!(panel.chosen_row(), Some(2), "still b");
    assert!(key(&mut panel, ViewerKey::Enter));
    let asked = match panel.take_action() {
        Some(ToolPanelAction::View(ViewerAction::Ask(asked))) => format!("{asked:?}"),
        other => panic!("not a request: {other:?}"),
    };
    assert!(asked.contains("\"b\""), "{asked}");
}

/// Tab goes from the rows to the search and back.
#[test]
fn tab_goes_between_the_search_and_the_rows() {
    let mut panel = listed(vec![session("a", 3)]);
    assert!(!panel.typing());
    assert!(key(&mut panel, ViewerKey::Tab));
    assert!(panel.typing(), "to the search");
    assert!(key(&mut panel, ViewerKey::Tab));
    assert!(!panel.typing(), "back to the rows");
    assert!(key(&mut panel, ViewerKey::Down), "the rows have the keys now");
    assert_eq!(panel.chosen_row(), Some(0));
}

/// ↵ on "Show more…" reads more and the rows keep the keyboard: nothing opened takes it, so
/// the next ↓ still moves through them.
#[test]
fn enter_on_show_more_keeps_the_keys() {
    let mut panel = listed(vec![session("a", 3), session("b", 2)]);
    panel.more = true;
    panel.shown_for = None;
    crate::panel::tests::rows_drawn(&mut panel);
    let row = at(&mut panel, 1);
    assert!(panel.click(row).is_none());
    assert!(panel.release());
    let _ = panel.take_action();
    assert!(key(&mut panel, ViewerKey::Down));
    assert_eq!(panel.rows.get(panel.chosen_row().unwrap_or(0)), Some(&Row::More));
    let before = panel.limit;
    assert!(key(&mut panel, ViewerKey::Enter));
    assert_eq!(panel.limit, before + crate::panel::MORE, "more asked for");
    assert!(panel.keeps_keyboard(), "the rows keep the keys");
}
