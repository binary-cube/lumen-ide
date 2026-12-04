use super::*;

/// JSON and tables look like data; code, prose and one line don't.
#[test]
fn data_is_told_from_code() {
    assert!(looks_like_data("  [{\"a\": 1}, {\"a\": 2}]"));
    assert!(looks_like_data("{\"rows\": []}"));
    assert!(looks_like_data("name,age\nAna,30\nIon,41\n"));
    assert!(looks_like_data("name\tage\nAna\t30\n"));
    assert!(looks_like_data("a;b;c\n1;2;3\n"));
    assert!(!looks_like_data("<?php"));
    assert!(!looks_like_data("function f($a, $b) {\n    return $a;\n}\n"));
    assert!(!looks_like_data("Just a sentence, with a comma."));
    assert!(!looks_like_data(""));
}

/// Code that starts like JSON or has commas on each line isn't data.
#[test]
fn code_shaped_like_data_is_not_data() {
    assert!(!looks_like_data("[$a, $b] = f();"));
    assert!(!looks_like_data("{\n    return $a;\n}"));
    assert!(!looks_like_data("foo($a, $b);\nbar($c, $d);"));
    assert!(!looks_like_data("f(a, b)\ng(c, d)"));
    assert!(looks_like_data("[1, 2, 3]"));
    assert!(looks_like_data("[\n  {\"a\": 1}\n]"));
}

/// Only the start is looked at, and never cut inside a character.
#[test]
fn a_long_text_is_looked_at_by_its_start() {
    let long = format!("x,y\n{}", "1,2\n".repeat(100_000));
    assert!(looks_like_data(&long));
    let wide = "é".repeat(5000);
    assert!(!looks_like_data(&wide));
}

/// A table drawn with bars looks like data, its rule included; a Markdown text holds a table
/// when a rule follows a line with bars.
#[test]
fn tables_drawn_with_bars_are_data() {
    assert!(looks_like_data("| Nume | Valoare |\n| :--- | :---: |\n| Produs A | 120 |\n"));
    assert!(looks_like_data(" id | name\n----+-----\n 1 | Ana\n"));
    assert!(holds_a_table("# Report\n\nWords.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n"));
    assert!(!holds_a_table("# Report\n\nWords | with a bar.\n\n- a list\n"));
}
