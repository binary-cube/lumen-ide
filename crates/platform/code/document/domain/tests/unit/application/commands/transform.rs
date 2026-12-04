use super::*;
use kernel::transforms::{LOWER_CASE, TOGGLE_CASE, UPPER_CASE};

fn doc_with(text: &str, selections: Vec<Selection>) -> Document {
    let mut d = Document::new(text);
    d.set_selections(Selections::new(selections, 0));
    d
}

fn text(d: &Document) -> String {
    d.buffer().to_string()
}

/// Upper, lower, and the toggle: upper unless all of it already is.
#[test]
fn a_selection_changes_case() {
    let mut d = doc_with("let userName = 1;", vec![Selection::new(4, 12)]);
    transform(&mut d, &UPPER_CASE);
    assert_eq!(text(&d), "let USERNAME = 1;");
    assert_eq!(d.selections().primary().range(), 4..12, "still selected");
    transform(&mut d, &TOGGLE_CASE);
    assert_eq!(text(&d), "let username = 1;", "all upper: the toggle lowers it");
    transform(&mut d, &TOGGLE_CASE);
    assert_eq!(text(&d), "let USERNAME = 1;", "some lower: the toggle raises it");
    transform(&mut d, &LOWER_CASE);
    assert_eq!(text(&d), "let username = 1;");
}

/// A cursor with nothing selected: its word, the cursor where it was; in spaces, nothing.
#[test]
fn a_cursor_changes_its_word() {
    let mut d = doc_with("call fooBar now", vec![Selection::cursor(7)]);
    transform(&mut d, &UPPER_CASE);
    assert_eq!(text(&d), "call FOOBAR now");
    assert_eq!(d.selections().primary().head, 7);
    let mut spaces = doc_with("a   b", vec![Selection::cursor(2)]);
    transform(&mut spaces, &UPPER_CASE);
    assert_eq!(text(&spaces), "a   b");
}

/// Several selections at once, one step undone together; Unicode's rules, the selections
/// over the new (longer) text.
#[test]
fn every_selection_changes_in_one_step() {
    let mut d = doc_with("straße and ß", vec![Selection::new(0, 7), Selection::new(12, 14)]);
    transform(&mut d, &UPPER_CASE);
    assert_eq!(text(&d), "STRASSE and SS");
    let ranges: Vec<_> = d.selections().iter().map(Selection::range).collect();
    assert_eq!(ranges, [0..7, 12..14]);
    d.undo();
    assert_eq!(text(&d), "straße and ß", "one undo for all of them");
}

/// Two cursors in one word change it once, and a cursor after it lands where it should over
/// the longer text (`ŉ`, two bytes, is `ʼN`, three, in upper case).
#[test]
fn cursors_in_one_word_change_it_once() {
    let mut d = doc_with(
        "a\u{149}b x \u{149}",
        vec![Selection::cursor(1), Selection::cursor(3), Selection::cursor(7)],
    );
    transform(&mut d, &UPPER_CASE);
    assert_eq!(text(&d), "A\u{2bc}NB x \u{2bc}N");
    let heads: Vec<_> = d.selections().iter().map(|s| s.head).collect();
    assert_eq!(heads, [1, 3, 8], "the first two in their word, the third moved by its growth");
    d.undo();
    assert_eq!(text(&d), "a\u{149}b x \u{149}");
}

/// A selection made backwards stays backwards: its head where it was, at the start.
#[test]
fn a_backward_selection_keeps_its_way() {
    let mut d = doc_with("let name = 1;", vec![Selection::new(8, 4)]);
    transform(&mut d, &UPPER_CASE);
    assert_eq!(text(&d), "let NAME = 1;");
    let s = d.selections().primary();
    assert_eq!((s.anchor, s.head), (8, 4));
}

/// A word made longer moves the selections after it by as much; a selection over it covers
/// its new text.
#[test]
fn a_longer_word_moves_what_follows() {
    let mut d = doc_with("\u{149} ab", vec![Selection::new(0, 2), Selection::new(3, 5)]);
    transform(&mut d, &UPPER_CASE);
    assert_eq!(text(&d), "\u{2bc}N AB");
    let ranges: Vec<_> = d.selections().iter().map(Selection::range).collect();
    assert_eq!(ranges, [0..3, 4..6]);
}
