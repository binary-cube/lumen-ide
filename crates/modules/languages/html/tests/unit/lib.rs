use super::*;
use syntax_ts::Grammars;

#[test]
fn queries_compile() {
    let mut g = Grammars::default();
    g.register(grammar());
    assert_eq!(g.validate(), Vec::<String>::new());
}

/// Its servers as described (`SERVERS`), read with the contract's own rules.
fn described() -> Vec<code_intelligence::servers::described::ServerSpec> {
    code_intelligence::servers::described::parse(SERVERS.toml, SERVERS.module).unwrap()
}

/// Its server: no diagnostics of its own, its embedded modes off, from the shared bundle; its
/// suggestions shown as the built-in engine shows tags, attributes and values.
#[test]
fn its_server_is_described() {
    use code_intelligence::CompletionKind;
    let html = described().remove(0);
    assert_eq!(html.name, "vscode-html");
    assert_eq!(html.built_in, ["diagnostics"]);
    let embedded = &html.initialization_options["embeddedLanguages"];
    assert_eq!(embedded["css"].as_bool(), Some(false));
    assert_eq!(embedded["javascript"].as_bool(), Some(false));
    assert_eq!(html.bundle.as_deref(), Some("vscode-langservers-extracted"));
    let kinds =
        code_intelligence::servers::kinds::CompletionKinds::parse(&html.completion_kinds).unwrap();
    assert_eq!(
        [kinds.of(10), kinds.of(12), kinds.of(11)],
        [CompletionKind::Tag, CompletionKind::Attribute, CompletionKind::Value]
    );
}

/// Its built-in templates are read with the contract's own rules, the document's under both
/// its abbreviations, with its places.
#[test]
fn its_templates_are_read_whole() {
    use extensions::Checked;
    assert_eq!(TEMPLATES.check(), Ok(()));
    let templates = TEMPLATES.templates();
    let doc = templates.iter().find(|t| t.abbreviations.iter().any(|a| a == "doc")).unwrap();
    assert!(doc.abbreviations.iter().any(|a| a == "!"));
    assert!(doc.abbreviations.iter().any(|a| a == "html:5"), "Emmet's name for it too");
    let body = snippet_syntax::parse(&doc.body).unwrap();
    assert_eq!(body.places(), [1, 2, 0], "the language, the title, the body");
    assert_eq!(body.variables(), ["FILE_BASE"]);
}

#[test]
fn a_template_s_place_is_the_text_or_a_tag() {
    use code_intelligence::LanguageIntelligence;
    let at = |text: &str| {
        let offset = text.find('|').unwrap();
        HtmlIntelligence.template_context(&text.replace('|', ""), offset)
    };
    assert_eq!(at("<body>\n  |\n</body>"), Some("text"));
    assert_eq!(at("<p>Some words |</p>"), Some("text"));
    assert_eq!(at("<div class=\"a\" |"), Some("tag"));
    assert_eq!(at("a < b |"), Some("text"), "a lone sign isn't a tag");
    assert_eq!(at("<!-- a note |"), None);
    assert_eq!(extensions::Checked::check(&templates::LANGUAGE), Ok(()));
}
