use super::*;
use crate::Point;
use crate::tests::painted;
use crate::views::panel::Node;
use ui_components::{KeyReach, ToolPanel};

/// Where outline row `n` was drawn.
fn row_rect(panel: &StructurePanel, n: usize) -> crate::Rect {
    let drawn = panel.outline.0.list().drawn().iter();
    drawn.into_iter().find(|(_, m)| *m == n).map(|(r, _)| *r).expect("the row shown")
}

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
    let rect = row_rect(&panel, 3);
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
    panel.choose_at();
    assert_eq!(panel.lit_row(), Some(39), "kept");
    // The keyboard elsewhere (the app says so at its paint): the row at the cursor lit.
    panel.outline.0.list_mut().cursor_mut().follow_focus(false);
    assert_eq!(panel.lit_row(), None, "none at the cursor");
}

/// The row chosen is a declaration: the outline made anew with one more above it, the same
/// declaration stays chosen; gone, none is.
#[test]
fn the_row_chosen_follows_its_declaration() {
    let mut panel = StructurePanel::default();
    painted(&mut panel, 10, 300.0, 400.0);
    panel.kept = Some(4);
    panel.outline.0.list_mut().cursor_mut().take_keys();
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
    assert_eq!(panel.kept, None);
}

/// The row the keys chose is kept while the keyboard is elsewhere (the one at the cursor lit
/// meanwhile), and the keys go on from it when they come back; with none chosen, they start
/// from the declaration at the cursor, never the top.
#[test]
fn the_keys_come_back_to_their_row_or_start_at_the_cursor() {
    let mut panel = StructurePanel::default();
    painted(&mut panel, 40, 300.0, 600.0);
    panel.nodes[20].active = true;
    panel.outline.0.list_mut().cursor_mut().take_keys();
    assert!(key(&mut panel, ViewerKey::Down), "↓ from the cursor's row");
    assert_eq!(panel.lit_row(), Some(21));
    panel.focus_lost();
    panel.follow_lit();
    assert_eq!(panel.lit_row(), Some(20), "the cursor's row lit meanwhile");
    assert_eq!(panel.outline.0.list().chosen(), Some(&20));
    assert!(key(&mut panel, ViewerKey::Down), "the keys back");
    assert_eq!(panel.lit_row(), Some(22), "from their own row");
}

/// No file any more (another kind of tab): the outline empties for the tree too, so a key
/// finds no row of the file gone.
#[test]
fn no_file_leaves_no_rows_for_the_keys() {
    let mut panel = StructurePanel::default();
    painted(&mut panel, 40, 300.0, 400.0);
    let line_of = |_: usize| 0;
    panel.update(&ui_components::PanelContext {
        path: None,
        file: None,
        sigil: None,
        cursor: 0,
        line_of: &line_of,
        header: None,
        problems: &[],
    });
    panel.outline.0.list_mut().cursor_mut().take_keys();
    key(&mut panel, ViewerKey::End);
    assert_eq!(panel.kept, None, "no row of the file gone chosen");
    assert_eq!(panel.outline.0.list().chosen(), None);
}

/// Two classes of three members each.
fn classes() -> Vec<Node> {
    let node = |label: &str, depth, i| Node {
        label: label.to_owned(),
        glyph: if depth == 0 { "C" } else { "ƒ" },
        depth,
        offset: i,
        symbol: i,
        active: false,
        private: false,
        note: None,
    };
    let names = ["Car", "start", "stop", "park", "Bike", "ring", "ride", "lock"];
    names.iter().enumerate().map(|(i, n)| node(n, usize::from(i % 4 != 0), i)).collect()
}

/// The panel painted with `nodes` (a new outline each time).
fn painted_with(panel: &mut StructurePanel, nodes: Vec<Node>) {
    panel.nodes = nodes;
    panel.outline_generation += 1;
    repainted(panel);
}

/// Drawn again with the same outline (as the app draws between two inputs).
/// Draws it again; what its parts wished while drawn.
fn repainted(panel: &mut StructurePanel) -> render_api::FrameWish {
    let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
    let (mut text, mut scene) = (crate::TextSystem::new(), crate::Scene::default());
    panel.paint(ui_components::ViewerPaint {
        bounds: crate::Rect::new((0.0, 0.0), (300.0, 600.0)),
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
    scene.frame_wish()
}

/// A class folds by its chevron (its members hidden) and a click on its row shows it in the
/// editor; ← and → fold and open it, ↵ shows it; the fold stays on the class when the outline
/// is made anew (a declaration added above it), and the cursor moving into one of its members
/// opens it.
#[test]
fn a_class_folds_and_its_fold_follows_it() {
    let mut panel = StructurePanel::default();
    painted_with(&mut panel, classes());
    let shown = |panel: &mut StructurePanel| panel.outline.0.list().drawn().len();
    assert_eq!(shown(&mut panel), 8);
    // Its chevron: folded, nothing revealed.
    let car = row_rect(&panel, 0);
    let chevron = Point::new(car.min_x() + 14.0 + 6.0, car.center().y);
    assert_eq!(panel.click(chevron), None);
    painted_with(&mut panel, classes());
    assert_eq!(shown(&mut panel), 5, "Car's members hidden");
    // Its row: shown in the editor.
    let car = row_rect(&panel, 0);
    assert_eq!(
        panel.click(Point::new(car.center().x, car.center().y)),
        Some(ToolPanelAction::Reveal(0))
    );
    // → opens it, ← folds it again, ↵ shows it.
    assert!(key(&mut panel, ViewerKey::Right));
    let sliding = repainted(&mut panel);
    // Its slide wants a frame each refresh, asked by the outline itself (never left to the
    // mouse).
    assert!(sliding.wished().any(|(by, _)| by == "list"), "the fold slides");
    // Settled at once (listed anew), then counted.
    painted_with(&mut panel, classes());
    assert_eq!(shown(&mut panel), 8, "opened");
    assert!(key(&mut panel, ViewerKey::Left));
    painted_with(&mut panel, classes());
    assert_eq!(shown(&mut panel), 5, "folded");
    assert!(key(&mut panel, ViewerKey::Enter));
    assert_eq!(panel.take_action(), Some(ToolPanelAction::Reveal(0)));
    // Made anew with a declaration above it: Car still folded.
    let more = || {
        let mut nodes = classes();
        nodes.insert(0, Node { label: "helper".into(), depth: 0, ..classes().remove(1) });
        nodes
    };
    panel.nodes = more();
    panel.outline_generation += 1;
    panel.fold_again();
    painted_with(&mut panel, more());
    assert_eq!(shown(&mut panel), 6, "helper, Car folded, Bike and its three");
    // The cursor in one of Car's members: Car opened.
    panel.open_to(2);
    painted_with(&mut panel, more());
    assert_eq!(shown(&mut panel), 9);
}
