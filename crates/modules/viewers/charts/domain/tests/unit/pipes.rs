use super::*;
use charts_model::Tabular;

/// A Markdown table (the one a user tried): its header, its rule left out, its numbers read
/// as numbers.
#[test]
fn a_markdown_table_is_read_with_its_numbers() {
    let text = "| Nume | Valoare |\n| :--- | :---: |\n| Produs A | 120 |\n| Produs B | 250 |\n\
                | Produs C | 180 |\n";
    let found = tables(text, Limits::default());
    assert_eq!(found.len(), 1);
    let t = &found[0];
    let names: Vec<&str> = t.columns().iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Nume", "Valoare"]);
    assert_eq!(t.rows(), 3, "the rule isn't a row");
    assert_eq!(t.number(1, 1), Some(250.0));
    assert_eq!(t.text(2, 0).as_deref(), Some("Produs C"));
}

/// What a database's command line prints: framed by `+---+` rules, or a `---+---` rule under
/// the header.
#[test]
fn a_command_lines_tables_are_read() {
    let framed = "+----+-------+\n| id | name  |\n+----+-------+\n|  1 | Ana   |\n|  2 | Ion   |\n\
                  +----+-------+\n";
    let t = &tables(framed, Limits::default())[0];
    assert_eq!(t.columns()[1].name, "name");
    assert_eq!((t.rows(), t.number(1, 0)), (2, Some(2.0)));
    let plain = " id | name\n----+------\n  1 | Ana\n  2 | Ion\n";
    let t = &tables(plain, Limits::default())[0];
    assert_eq!((t.columns()[0].name.as_str(), t.rows()), ("id", 2));
}

/// A Markdown file: each table among its prose, apart; a `\|` stays a bar in its cell.
#[test]
fn every_table_of_a_text_is_found() {
    let text = "# Report\n\nSome words.\n\n| a | b |\n|---|---|\n| 1 | x \\| y |\n\nMore.\n\n\
                | c | d |\n|---|---|\n| 3 | 4 |\n| 5 | 6 |\n";
    let found = tables(text, Limits::default());
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].text(0, 1).as_deref(), Some("x | y"));
    assert_eq!(found[1].rows(), 2);
}

/// Prose with a bar here and there is no table.
#[test]
fn prose_with_bars_is_no_table() {
    assert!(tables("a | b\nnothing else\n", Limits::default()).is_empty());
    assert!(tables("just words\n", Limits::default()).is_empty());
    assert!(!starts_with_table("a|b|c\n1|2|3\n"), "a text split by bars: delimited, not drawn");
}

/// Told by its content (a table drawn with bars, not lines split by bars); a Markdown file's
/// tables found among its prose, a block of JSON in it read as JSON.
#[test]
fn bars_are_told_from_delimited_lines() {
    use crate::detect::{Format, by_content, detect};
    assert_eq!(by_content("| a | b |\n|---|---|\n| 1 | 2 |\n"), Format::Pipes);
    assert_eq!(by_content(" id | name\n----+-----\n 1 | Ana\n"), Format::Pipes);
    assert_eq!(by_content("a|b|c\n1|2|3\n"), Format::Csv(b'|'));
    assert_eq!(detect("notes.md", "# Title\n\n| a | b |\n|---|---|\n| 1 | 2 |\n"), Format::Pipes);
    assert_eq!(detect("notes.md", "[1, 2, 3]"), Format::Json);
    let found =
        crate::tables("notes.md", "# T\n\n| a | b |\n|---|---|\n| 1 | 2 |\n", Limits::default());
    assert_eq!(found.len(), 1);
}

/// A Markdown file's HTML table (`<table>` past its start) is found beside its bars' ones.
#[test]
fn a_markdown_files_html_table_is_found_too() {
    let text = "# Prices\n\nWords first.\n\n<table><tr><th>a</th><th>b</th></tr>\
                <tr><td>x</td><td>1</td></tr><tr><td>y</td><td>2</td></tr></table>\n";
    let found = crate::tables("prices.md", text, Limits::default());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].number(1, 1), Some(2.0));
}

/// YAML opening with `---`, a heading's underline, an SQL comment: no table drawn with bars
/// (the content is what it was).
#[test]
fn a_rule_alone_is_no_table() {
    use crate::detect::{Format, by_content};
    assert_eq!(by_content("---\nname: a\nage: 3\n"), Format::Yaml);
    assert!(!holds_table("Title | more\n-----\nWords.\n"), "a heading's underline");
    assert!(!holds_table("---\ntitle: x\n---\n"), "front matter");
    assert!(!starts_with_table("-- a comment\nselect 1;\n"));
}

/// In a Markdown file: a CSV or YAML selected is what it is; the whole file holding a table
/// is its tables, whatever it starts with (a badge's `[`, an HTML paragraph).
#[test]
fn a_markdown_files_selection_and_whole_text_are_told_apart() {
    use crate::detect::{Format, detect};
    assert_eq!(detect("notes.md", "a,b\n1,2\n3,4\n"), Format::Csv(b','));
    assert_eq!(detect("notes.md", "a|b\n1|2\n"), Format::Csv(b'|'));
    let readme = "[![build](x.svg)](y)\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";
    assert_eq!(detect("README.md", readme), Format::Pipes);
    let html = "<p align=\"center\">x</p>\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";
    assert_eq!(crate::tables("README.md", html, Limits::default()).len(), 1);
}

/// The limits hold while reading: rows past them only counted, cells past them never split.
#[test]
fn the_limits_hold_while_reading() {
    let mut text = String::from("| a | b |\n|---|---|\n");
    for i in 0..50 {
        text.push_str(&format!("| {i} | x |\n"));
    }
    let limits = Limits { rows: 10, columns: 1, ..Limits::default() };
    let t = &tables(&text, limits)[0];
    assert_eq!((t.rows(), t.left_out, t.columns().len()), (10, 40, 1));
}

/// A Markdown file's bars' tables and HTML ones are named apart.
#[test]
fn bars_and_html_tables_are_named_apart() {
    let text = "| a | b |\n|---|---|\n| 1 | 2 |\n\nWords.\n\n<table><tr><th>c</th></tr><tr><td>3</td></tr></table>\n";
    let found = crate::tables("x.md", text, Limits::default());
    assert_eq!(found.len(), 2);
    assert_ne!(found[0].path, found[1].path);
}
