use super::*;
use crate::workbench::paint::panels::tests::{opened, rings};

/// A tool window making its views (one at the bottom), as registered: named by none.
fn bottom_window(wb: &Workbench) -> &'static str {
    let makes = |t: &&std::sync::Arc<dyn ui_workbench::ToolWindowProvider>| {
        t.dock() == ui_workbench::Dock::Bottom
            && matches!(t.content(), ui_workbench::ToolContent::Views { new: Some(_), .. })
    };
    wb.support.tools.iter().find(makes).map(|t| t.id()).expect("a bottom window")
}

/// One place says which card has the keyboard, for every place the focus can be: the
/// editor's (its find bar too), a side panel's, the bottom window's only while shown, none
/// while a modal takes the keys; never more than one drawn.
#[test]
fn one_card_at_most_says_where_the_keys_are() {
    let (mut wb, _scratch) = opened();
    let dock = wb.tools.sides.first().map(|s| s.dock).expect("the project panel");
    for (focus, wanted) in [
        (Focus::Editor, Some(wb.card)),
        (Focus::Find, Some(wb.card)),
        (Focus::Side(dock), wb.tools.sides.first().map(|s| s.bounds)),
    ] {
        wb.focus.owner = focus;
        assert_eq!(wb.keyed_card().map(|k| k.card), wanted, "{focus:?}");
        let drawn = rings(&mut wb);
        assert_eq!(drawn.len(), 1, "{focus:?}: {drawn:?}");
    }
    // The bottom window hidden: its focus outlines nothing.
    wb.focus.owner = Focus::Panel;
    assert!(!wb.tool_window_shown());
    assert_eq!(wb.keyed_card(), None);
    assert!(rings(&mut wb).is_empty());
    // Shown and having the keys: its card outlined, and only it.
    assert!(wb.toggle_tool(bottom_window(&wb)));
    wb.focus.owner = Focus::Panel;
    let drawn = rings(&mut wb);
    assert_eq!(drawn.len(), 1, "{drawn:?}");
    assert_eq!(drawn[0].bounds, wb.tools.bottom_bounds, "the bottom window's card");
    // A modal over everything takes the keys: no card outlined.
    wb.focus.owner = Focus::Editor;
    wb.open_about();
    assert_eq!(wb.keyed_card(), None, "the modal has the keys");
    assert!(rings(&mut wb).is_empty(), "none drawn");
}
