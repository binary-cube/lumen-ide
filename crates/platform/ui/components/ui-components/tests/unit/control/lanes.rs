use super::*;

/// A tree's lane takes the rows' keys (→ / ← too) and letters, with what each key reaches;
/// Tab, a space alone and controls are left to the others.
#[test]
fn a_tree_s_lane_takes_the_rows_keys_and_letters() {
    let mut asked = None;
    let mut lane = RowsLane::new(&mut asked);
    let shift = KeyReach { extend: true, ..KeyReach::default() };
    assert!(lane.key(ViewerKey::Left, KeyReach::default()));
    assert!(lane.key(ViewerKey::Down, shift));
    assert!(!lane.keeps_tab() && !lane.key(ViewerKey::Tab, KeyReach::default()));
    assert!(!lane.text(" ") && !lane.text("\u{7f}"));
    assert_eq!(asked, Some(RowsAsked::Key(ViewerKey::Down, shift)));
    let mut lane = RowsLane::new(&mut asked);
    assert!(lane.text("F"));
    assert_eq!(asked, Some(RowsAsked::Text("F".into())));
}

/// Flat lists that keep Tab and take any text: → / ← left to the others, Tab and a space
/// written down for the view.
#[test]
fn flat_lists_keep_tab_and_take_any_text() {
    let mut asked = None;
    let look = LaneLook { keeps_tab: true, flat: true, any_text: true };
    let mut lane = RowsLane { asked: &mut asked, look };
    assert!(!lane.key(ViewerKey::Left, KeyReach::default()));
    assert!(lane.keeps_tab() && lane.key(ViewerKey::Tab, KeyReach::default()));
    assert_eq!(lane.asked, &Some(RowsAsked::Key(ViewerKey::Tab, KeyReach::default())));
    assert!(lane.text(" "));
    assert_eq!(asked, Some(RowsAsked::Text(" ".into())));
}

/// A lane has no place of its own: a press or the mouse anywhere is the rows' view's (it hands
/// the lane the focus), never the lane's.
#[test]
fn a_lane_takes_no_press_nor_hover() {
    let mut asked = None;
    let mut lane = RowsLane::new(&mut asked);
    let p = kernel::Point::new(10.0, 10.0);
    assert!(!lane.hit(p));
    assert_eq!(lane.press(p, 1), crate::control::Press::Ignored);
    assert!(!lane.hover(Some(p)) && !lane.hover(None));
    assert_eq!(asked, None);
}
