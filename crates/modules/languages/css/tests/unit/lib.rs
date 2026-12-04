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

/// Its server: CSS and SCSS, from the shared bundle; the built-in engine keeps deprecations and
/// renames; a CSS property suggested shows as the built-in engine shows it.
#[test]
fn its_server_is_described() {
    let css = described().remove(0);
    assert_eq!(css.name, "vscode-css");
    assert_eq!(css.languages, ["css", "scss"]);
    assert_eq!(css.built_in, ["deprecated", "rename"]);
    assert_eq!(css.bundle.as_deref(), Some("vscode-langservers-extracted"));
    let kinds =
        code_intelligence::servers::kinds::CompletionKinds::parse(&css.completion_kinds).unwrap();
    assert_eq!(kinds.of(10), code_intelligence::CompletionKind::Attribute, "a CSS property");
}
