use super::*;
use crate::panel::ROW;
use crate::panel::tests::{listed, session};
use kernel::Point;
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
    panel.row_h = ROW;
    let row = |n: f32| Point::new(50.0, n * ROW + 5.0);
    assert!(!key(&mut panel, ViewerKey::Down), "not clicked into: not its keys");
    assert!(panel.click(row(1.0)).is_none());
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
    assert!(panel.click(row(0.0)).is_none());
    assert!(panel.text_on_rows("s"));
    assert_eq!(panel.query.text(), "sess", "kept, the letter at its end");
    // The keyboard elsewhere: no key is the rows'.
    panel.focus_lost();
    assert!(!key(&mut panel, ViewerKey::Up));
}

/// The row chosen is a session, not a place: a newer one coming in above it, it stays on the
/// same session (↵ continues that one).
#[test]
fn the_row_chosen_follows_its_session() {
    let mut panel = listed(vec![session("a", 3), session("b", 2)]);
    panel.row_h = ROW;
    assert!(panel.click(Point::new(50.0, ROW + 5.0)).is_none());
    assert!(panel.release());
    let _ = panel.take_action();
    assert_eq!(panel.chosen_row(), Some(1), "b");
    // Read again: a newer session first.
    panel.sessions = vec![session("n", 9), session("a", 3), session("b", 2)];
    panel.shown_for = None;
    panel.filter();
    assert_eq!(panel.chosen_row(), Some(2), "still b");
    assert!(key(&mut panel, ViewerKey::Enter));
    let asked = match panel.take_action() {
        Some(ToolPanelAction::View(ViewerAction::Ask(asked))) => format!("{asked:?}"),
        other => panic!("not a request: {other:?}"),
    };
    assert!(asked.contains("\"b\""), "{asked}");
}
