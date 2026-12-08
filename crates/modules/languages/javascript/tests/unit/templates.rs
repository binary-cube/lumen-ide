use extensions::Checked;

use super::*;

/// The place where `|` is in `text`.
fn at(text: &str) -> Option<&'static str> {
    let offset = text.find('|').unwrap();
    context(&text.replace('|', ""), offset)
}

#[test]
fn its_templates_are_read_whole_and_typescript_takes_them() {
    assert_eq!(PACK.check(), Ok(()));
    assert!(LANGUAGES.iter().all(|l| l.check().is_ok()));
    assert!(PACK.templates().iter().all(|t| t.languages == ["javascript"]), "one family");
    let typescript = LANGUAGES.iter().find(|l| l.language == "typescript").unwrap();
    assert_eq!(typescript.parents, ["javascript"]);
}

#[test]
fn a_class_s_body_is_told_from_a_function_s() {
    let class = "export class Cart {\n  items = [];\n\n  |\n}";
    assert_eq!(at(class), Some("class-body"));
    let method = "class Cart {\n  total() {\n    |\n  }\n}";
    assert_eq!(at(method), Some("statement"), "a class's template isn't offered there");
    assert_eq!(at("const xs = items.map(|"), Some("expression"));
    assert_eq!(at("import a from 'a';\n|"), Some("top"));
    assert_eq!(at("const s = `a { |`"), None, "in a string");
}
