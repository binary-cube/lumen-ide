//! A jump's filter: the names fuzzily first, then the texts, only so far.
// The places lit in a line: often only one range.
#![allow(clippy::single_range_in_vec_init)]

use super::*;

fn names(found: &[Found], items: &[(&str, Option<&str>)]) -> Vec<String> {
    found.iter().map(|f| items[f.index].0.to_owned()).collect()
}

#[test]
fn an_empty_filter_lists_every_console_in_its_order() {
    let items = [("console", None), ("console_1", Some("SELECT 1"))];
    let found = filter("  ", &items);
    assert_eq!(names(&found, &items), ["console", "console_1"]);
    assert!(found.iter().all(|f| f.name_lit.is_empty() && f.line.is_none()));
}

#[test]
fn the_names_match_fuzzily_before_the_texts() {
    let items = [
        ("console", Some("SELECT * FROM orders;")),
        ("orders_by_day", Some("SELECT 1;")),
        ("report", Some("-- totals\nSELECT sum(total)\nFROM Orders o")),
        ("misc", Some("SELECT id FROM x")),
    ];
    let found = filter("ord", &items);
    assert_eq!(names(&found, &items), ["orders_by_day", "console", "report"]);
    // The name's characters matched, lit.
    assert_eq!(found[0].name_lit, [0..1, 1..2, 2..3]);
    // A text's first line holding it (any case), trimmed, what matched lit.
    assert_eq!(found[1].line, Some(("SELECT * FROM orders;".to_owned(), vec![14..17])));
    assert_eq!(found[2].line, Some(("FROM Orders o".to_owned(), vec![5..8])));
    // Fuzzy in the names: `obd` is orders_by_day's words.
    assert_eq!(names(&filter("obd", &items), &items), ["orders_by_day"]);
    // A text's characters close together, not scattered over a line.
    assert!(filter("zzz", &items).is_empty());
    let found = filter("smtl", &[("x", Some("SELECT sum(total) FROM t"))]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line.as_ref().map(|(l, _)| l.as_str()), Some("SELECT sum(total) FROM t"));
    assert!(filter("sfa", &[("x", Some("SELECT * FROM t WHERE a = 1"))]).is_empty());
}

#[test]
fn a_console_s_text_is_looked_at_only_so_far() {
    let mut text = "-- x\n".repeat(TEXT_MAX / 5 + 10);
    text.push_str("SELECT needle");
    assert!(filter("needle", &[("c", Some(&text))]).is_empty());
}
