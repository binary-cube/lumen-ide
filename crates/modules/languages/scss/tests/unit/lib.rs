use super::*;
use syntax_ts::Grammars;

#[test]
fn queries_compile() {
    let mut g = Grammars::default();
    g.register(grammar());
    assert_eq!(g.validate(), Vec::<String>::new());
}

#[test]
fn its_templates_are_read_whole() {
    use extensions::Checked;
    assert_eq!(super::TEMPLATES.check(), Ok(()));
    let templates = super::TEMPLATES.templates();
    assert!(!templates.is_empty());
    assert!(templates.iter().all(|t| t.languages == ["scss"]));
}
