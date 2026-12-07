use super::*;
use crate::window::tests::{folder, paint, settle};
use ui_components::ToolPanel;

fn chosen(panel: &DiagramsPanel) -> String {
    let path = panel.tree.list().chosen();
    panel.entries.iter().find(|e| Some(&e.path) == path).map(|e| e.name.clone()).unwrap_or_default()
}

/// Clicked into, the rows move with the keys: ↓ ↑ End, ← folds a folder, → unfolds it and
/// goes into it, ← from a diagram goes up to its folder, ↵ opens a diagram (its tab then has
/// the keyboard); a name being typed takes the keys; the keyboard elsewhere, none are its.
#[test]
fn the_diagrams_move_with_the_keys() {
    let dir = folder();
    let mut panel = DiagramsPanel::default();
    panel.show(dir.to_path_buf());
    paint(&mut panel);
    settle(&mut panel);
    paint(&mut panel);
    assert!(panel.takes_keys());
    let flows = panel.drawn_rows().first().map(|(r, _)| r.center()).unwrap();
    assert_eq!(panel.click(flows), None, "a folder clicked folds");
    assert_eq!(chosen(&panel), "Flows");
    assert!(panel.edit_key(ViewerKey::Right), "unfolded");
    assert!(panel.edit_key(ViewerKey::Right), "into it");
    assert_eq!(chosen(&panel), "login.drawio");
    assert!(panel.edit_key(ViewerKey::Left), "up to its folder");
    assert_eq!(chosen(&panel), "Flows");
    assert!(panel.edit_key(ViewerKey::Left), "folded");
    assert!(panel.edit_key(ViewerKey::Down));
    assert_eq!(chosen(&panel), "api.DRAWIO", "past the folded folder's diagram");
    assert!(panel.edit_key(ViewerKey::End));
    assert_eq!(chosen(&panel), "arch.drawio");
    assert_eq!(panel.current.as_deref(), Some(dir.as_ref()), "something new goes beside it");
    assert!(panel.edit_key(ViewerKey::Down), "at the bottom: taken");
    assert_eq!(chosen(&panel), "arch.drawio", "nothing moves");
    // Letters jump to a name.
    assert!(panel.text_on_rows("ap"));
    assert_eq!(chosen(&panel), "api.DRAWIO");
    assert!(panel.edit_key(ViewerKey::End));
    assert!(panel.edit_key(ViewerKey::Enter));
    assert_eq!(
        panel.take_action(),
        Some(ToolPanelAction::View(ui_components::ViewerAction::Open(
            workbench_model::FileOpening::of(dir.join("arch.drawio"))
        )))
    );
    assert!(!panel.keeps_keyboard(), "its tab takes the keys");
    // A name typed: the keys are its field's, the rows stay.
    panel.tree.list_mut().begin_edit(dir.join("arch.drawio"), "");
    let _ = panel.edit_key(ViewerKey::Up);
    assert_eq!(chosen(&panel), "arch.drawio");
    // The keyboard elsewhere (the app says so at its paint): the row chosen in grey.
    panel.tree.list_mut().cursor_mut().follow_focus(false);
    let path = panel.tree.list().chosen().cloned().expect("a row chosen");
    assert!(panel.tree.list().cursor().highlight(&path).is_some_and(|h| h.inactive));
}

/// A diagram chosen with the keys is shown at once (in its group's provisional tab), the keys
/// staying in the window; a folder shows nothing.
#[test]
fn a_diagram_rested_on_is_browsed() {
    let dir = folder();
    let mut panel = DiagramsPanel::default();
    panel.show(dir.to_path_buf());
    paint(&mut panel);
    settle(&mut panel);
    paint(&mut panel);
    let clock = kernel::time::TestClock::stopped();
    let mut chosen = Vec::new();
    for _ in 0..panel.entries.len() {
        assert!(panel.row_key(ViewerKey::Down));
        panel.poll();
        chosen.push(panel.take_action());
        clock.advance(ui_components::list_view::REST_AFTER);
    }
    let glances: Vec<_> = chosen.into_iter().flatten().collect();
    let diagrams = panel.entries.iter().filter(|e| !e.is_dir);
    let expected: Vec<_> = diagrams
        .map(|e| {
            ToolPanelAction::View(ui_components::ViewerAction::Open(
                workbench_model::FileOpening::of(e.path.clone()).glance(),
            ))
        })
        .collect();
    assert_eq!(glances, expected, "each diagram once, no folder");
}
