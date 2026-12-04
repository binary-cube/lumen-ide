use super::*;
use crate::tests::painted;
use crate::views::panel::Node;
use ui_components::{KeyReach, ToolPanel};

fn key(panel: &mut StructurePanel, key: ViewerKey) -> bool {
    panel.edit_key_with(key, KeyReach::default())
}

/// Clicked into, the outline moves with the keys: a row clicked is chosen, ↓ End move it
/// (the outline scrolling to show it), ↵ reveals it in the editor (which then has the
/// keyboard); the keyboard gone elsewhere, the row at the cursor is lit again and the keys
/// aren't the panel's.
#[test]
fn the_outline_moves_with_the_keys() {
    let mut panel = StructurePanel::default();
    painted(&mut panel, 40, 300.0, 400.0);
    assert!(panel.takes_keys());
    let (rect, _) = panel
        .targets
        .iter()
        .find(|(_, a)| matches!(a, ToolPanelAction::Reveal(3)))
        .cloned()
        .expect("row 3 shown");
    assert!(matches!(panel.click(rect.center()), Some(ToolPanelAction::Reveal(3))));
    assert_eq!(panel.lit_row(), Some(3));
    assert!(key(&mut panel, ViewerKey::Down));
    assert_eq!(panel.lit_row(), Some(4));
    assert!(key(&mut panel, ViewerKey::End));
    assert_eq!(panel.lit_row(), Some(39));
    painted(&mut panel, 40, 300.0, 400.0);
    assert!(panel.scroll > 0.0, "scrolled to the row chosen");
    assert!(key(&mut panel, ViewerKey::Enter));
    assert!(matches!(panel.take_action(), Some(ToolPanelAction::Reveal(39))));
    assert!(!panel.keeps_keyboard(), "the editor takes the keys");
    // Letters jump to a declaration's name ("item12").
    assert!(panel.text_on_rows("item1"));
    assert_eq!(panel.lit_row(), Some(1), "item1");
    assert!(panel.text_on_rows("2"));
    assert_eq!(panel.lit_row(), Some(12), "item12");
    assert!(key(&mut panel, ViewerKey::End));
    // A click on something else than the outline keeps the row chosen.
    let elsewhere = ToolPanelAction::Reveal(usize::MAX);
    panel.choose_at(&elsewhere);
    assert_eq!(panel.lit_row(), Some(39), "kept");
    // The keyboard elsewhere (the app says so at its paint): the row at the cursor lit.
    panel.cursor.follow_focus(false);
    assert_eq!(panel.lit_row(), None, "none at the cursor");
}

/// The row chosen is a declaration: the outline made anew with one more above it, the same
/// declaration stays chosen; gone, none is.
#[test]
fn the_row_chosen_follows_its_declaration() {
    let mut panel = StructurePanel::default();
    painted(&mut panel, 10, 300.0, 400.0);
    panel.cursor.click(4);
    let chosen = panel.chosen_declaration();
    assert_eq!(chosen, Some(("item4".to_owned(), 0)));
    // Made anew, one declaration more above it.
    let added = Node {
        label: "added".into(),
        glyph: "m",
        depth: 0,
        offset: 0,
        symbol: 0,
        active: false,
        private: false,
        note: None,
    };
    panel.nodes.insert(0, added);
    panel.choose_again(chosen);
    assert_eq!(panel.lit_row(), Some(5), "item4, one row down");
    // Made anew without it: none chosen.
    let chosen = panel.chosen_declaration();
    panel.nodes.remove(5);
    panel.choose_again(chosen);
    assert_eq!(panel.cursor.chosen(), None);
}
