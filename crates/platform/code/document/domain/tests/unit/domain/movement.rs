use super::*;

#[test]
fn graphemes_cross_lines_and_combined_chars() {
    let b = TextBuffer::new("ae\u{301}\nx"); // "e" + combining accent = one grapheme
    assert_eq!(next_grapheme(&b, 1), 4);
    assert_eq!(prev_grapheme(&b, 4), 1);
    assert_eq!(next_grapheme(&b, 4), 5); // moves to the next line
    assert_eq!(prev_grapheme(&b, 5), 4);
    assert_eq!(prev_grapheme(&b, 0), 0);
}

#[test]
fn word_motions() {
    let b = TextBuffer::new("  $user->name = 1;");
    assert_eq!(word_right(&b, 0), 3); // whitespace, then `$`
    assert_eq!(word_right(&b, 3), 7); // `user`
    assert_eq!(word_left(&b, 7), 3);
    assert_eq!(word_left(&b, 9), 7); // `->`
}

#[test]
fn vertical_motion_keeps_goal_column() {
    let b = TextBuffer::new("abcdef\nab\nabcdef");
    let (o, goal) = move_head(&b, (5, None), (Motion::Down, 4));
    assert_eq!(o, 9); // the end of the short line
    let (o, _) = move_head(&b, (o, goal), (Motion::Down, 4));
    assert_eq!(o, 15);
}

#[test]
fn tabs_count_as_visual_columns() {
    let b = TextBuffer::new("\tx\n    y");
    assert_eq!(visual_column(&b, 1, 4), 4);
    assert_eq!(offset_at_column(&b, (1, 4, 4)), 7);
    let (o, _) = move_head(&b, (7, None), (Motion::Up, 4));
    assert_eq!(o, 1);
}

#[test]
fn smart_home_toggles() {
    let b = TextBuffer::new("    code");
    assert_eq!(move_head(&b, (6, None), (Motion::LineStart, 4)).0, 4);
    assert_eq!(move_head(&b, (4, None), (Motion::LineStart, 4)).0, 0);
}

/// On a line of megabytes (a minified file's), every step reads only around its offset and
/// lands where it does on a short line; a far column is counted by characters, there and back.
#[test]
fn steps_on_a_very_long_line() {
    let word = "abc ";
    let line = format!("{}ăș\tend", word.repeat(300_000));
    let buffer = TextBuffer::new(&format!("{line}\nnext"));
    let middle = word.len() * 150_000;
    assert_eq!(next_grapheme(&buffer, middle), middle + 1);
    assert_eq!(prev_grapheme(&buffer, middle), middle - 1);
    assert_eq!(word_right(&buffer, middle), middle + 3);
    assert_eq!(word_left(&buffer, middle + 3), middle);
    let far = visual_column(&buffer, middle, 4);
    assert_eq!(far as usize, middle, "counted by characters");
    assert_eq!(offset_at_column(&buffer, (0, far, 4)), middle, "and back");
    // Past the line's end: its end.
    assert_eq!(offset_at_column(&buffer, (0, u32::MAX, 4)), line.len());
    // A tab near a long line's start: counted as one both ways (up and down land back).
    let tabbed = TextBuffer::new(&format!("\tx{}", "y".repeat(100_000)));
    assert_eq!(visual_column(&tabbed, 2, 4), 2);
    assert_eq!(offset_at_column(&tabbed, (0, 2, 4)), 2);
    let mut shown = String::new();
    assert!(buffer.write_line_upto(0, 10, &mut shown), "cut");
    assert_eq!(shown, "abc abc ab");
    assert!(!buffer.write_line_upto(1, 10, &mut shown));
    assert_eq!(shown, "next");
}

/// A column after characters of several bytes is found after them (a binary search over
/// bytes, never stopping inside one).
#[test]
fn a_column_after_wide_characters() {
    let buffer = TextBuffer::new("ă\na😀bc\nșț");
    assert_eq!(buffer.char_offset(0, (1, buffer.line_end(0))), 2);
    let start = buffer.line_start(1);
    assert_eq!(buffer.char_offset(start, (4, buffer.line_end(1))), start + 7);
    assert_eq!(buffer.char_offset(start, (2, buffer.line_end(1))), start + 5);
    assert_eq!(offset_at_column(&buffer, (2, 1, 4)), buffer.line_start(2) + 2);
}
