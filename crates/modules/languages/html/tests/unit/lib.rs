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
