use extensions::Checked;

use super::*;

/// The place where `|` is in `text`.
fn at(text: &str) -> Option<&'static str> {
    let offset = text.find('|').unwrap();
    context(&text.replace('|', ""), offset)
}

#[test]
fn its_templates_are_read_whole() {
    assert_eq!(PACK.check(), Ok(()));
    assert_eq!(LANGUAGE.check(), Ok(()));
    let templates = PACK.templates();
    let methods: Vec<_> = templates
        .iter()
        .filter(|t| t.abbreviations.iter().any(|a| a == "fn"))
        .map(|t| t.context.as_deref())
        .collect();
    assert_eq!(methods, [None, Some("class-body"), Some("expression")]);
    let places: Vec<&str> = LANGUAGE.contexts.iter().map(|c| c.id).collect();
    let limited = templates.iter().filter_map(|t| t.context.as_deref());
    assert!(limited.clone().all(|c| places.contains(&c)), "only places it names");
}

#[test]
fn a_class_s_body_is_told_from_a_method_s() {
    let class = "<?php\n\nfinal class Invoice\n{\n    private int $total = 0;\n\n    |\n}\n";
    assert_eq!(at(class), Some("class-body"));
    let method = "<?php\nclass A\n{\n    public function f(): void\n    {\n        |\n    }\n}";
    assert_eq!(at(method), Some("statement"), "a class's template isn't offered there");
    assert_eq!(at("<?php\n\nnamespace App;\n\n|"), Some("top"));
    assert_eq!(at("<?php\n$doubled = array_map(|"), Some("expression"));
    assert_eq!(at("<?php\n// class A {\n|"), Some("top"), "a comment's brace isn't one");
    assert_eq!(at("<p>|</p><?php echo 1; ?>"), None, "the page's text");
}
