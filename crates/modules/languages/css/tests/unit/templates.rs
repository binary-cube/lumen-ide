use extensions::Checked;

use super::*;

/// The place where `|` is in `text` (a CSS one, or SCSS).
fn at(text: &str, scss: bool) -> Option<&'static str> {
    let offset = text.find('|').unwrap();
    context(&text.replace('|', ""), offset, scss)
}

#[test]
fn its_templates_are_read_whole_and_scss_takes_them() {
    assert_eq!(PACK.check(), Ok(()));
    assert!(LANGUAGES.iter().all(|l| l.check().is_ok()));
    assert!(PACK.templates().iter().all(|t| t.languages == ["css"]));
    assert_eq!(LANGUAGES[1].parents, ["css"]);
}

#[test]
fn a_declaration_s_template_is_only_in_a_rule() {
    assert_eq!(at(".card {\n  |\n}", false), Some("declaration"));
    assert_eq!(at(".card { color: red; }\n|", false), Some("top"));
    assert_eq!(at("@media (min-width: 40em) {\n  |\n}", false), Some("top"), "rules go there");
    assert_eq!(at("@media print {\n  .a {\n    |", false), Some("declaration"));
    assert_eq!(at(".media {\n  |", false), Some("declaration"), "a class, not the at-rule");
    assert_eq!(at("/* .a { */ |", false), Some("top"));
    assert_eq!(at("// .a {\n|", true), Some("top"), "SCSS's line comment");
}
