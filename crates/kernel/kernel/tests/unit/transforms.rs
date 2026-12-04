use super::*;

/// Upper, lower, and the toggle deciding for every piece together.
#[test]
fn the_case_transforms() {
    assert_eq!((UPPER_CASE.apply)(&["straße", "x"]), ["STRASSE", "X"]);
    assert_eq!((LOWER_CASE.apply)(&["MiXeD"]), ["mixed"]);
    assert_eq!((TOGGLE_CASE.apply)(&["ABC", "def"]), ["ABC", "DEF"], "one lower: all upper");
    assert_eq!((TOGGLE_CASE.apply)(&["ABC", "DEF"]), ["abc", "def"], "all upper: lower");
    assert_eq!(named("toggle_case").map(|t| t.id), Some("toggle_case"));
    assert!(named("unknown").is_none());
}

/// The word at a caret: letters, digits, `_`; none in spaces or punctuation; never split
/// inside a character.
#[test]
fn the_word_around_a_caret() {
    let text = "call fooBar_2 now, ăbc";
    assert_eq!(word_around(text, 7), Some(5..13));
    assert_eq!(word_around(text, 5), Some(5..13), "at its start");
    assert_eq!(word_around(text, 13), Some(5..13), "at its end");
    assert_eq!(word_around("a , b", 2), None, "punctuation");
    assert_eq!(word_around(text, 20), None, "inside a character");
    assert_eq!(word_around(text, 99), Some(19..23), "past the end: the last word");
}
