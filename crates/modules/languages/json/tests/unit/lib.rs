use super::*;
use syntax_ts::Grammars;

#[test]
fn queries_compile() {
    let mut g = Grammars::default();
    g.register(grammar());
    assert_eq!(g.validate(), Vec::<String>::new());
}

#[test]
fn sniffer_accepts_json_and_rejects_lookalikes() {
    let s = JsonSniffer;
    assert_eq!(s.sniff(r#"{"a": [1, 2.5e3, true, null], "b": "x\"y"}"#), Some(Confidence(90)));
    assert_eq!(s.sniff("  [1,2]  "), Some(Confidence(90)));
    assert_eq!(s.sniff("{}"), Some(Confidence(50)));
    assert_eq!(s.sniff("{ $a = 1; }"), None);
    assert_eq!(s.sniff("[1, 2"), None);
    assert_eq!(s.sniff("{\"a\": 1} trailing"), None);
    assert_eq!(s.sniff("hello"), None);
    assert_eq!(s.sniff("[toast]"), None);
}

/// `composer.json` and `package.json` are served with their schemas (kept beside the server:
/// nothing is downloaded).
#[test]
fn the_project_manifests_have_their_schemas() {
    let data = include_str!("../../data/language-servers.toml");
    for (file, schema) in [
        ("composer.json", "https://getcomposer.org/schema.json"),
        ("package.json", "https://json.schemastore.org/package.json"),
    ] {
        let line = data.lines().find(|l| l.contains(file) && l.contains("url =")).unwrap();
        assert!(line.contains(schema), "{file}");
    }
}

/// Its servers as described (`SERVERS`), read with the contract's own rules.
fn described() -> Vec<code_intelligence::servers::described::ServerSpec> {
    code_intelligence::servers::described::parse(SERVERS.toml, SERVERS.module).unwrap()
}

/// Its server: schemas only from the bundle (never downloaded), each under a folder it may
/// read; `tsconfig.json` is JSON with comments; from the shared bundle.
#[test]
fn its_server_is_described() {
    let json = described().remove(0);
    assert_eq!(json.name, "vscode-json");
    assert_eq!(json.initialization_options["handledSchemaProtocols"].to_string(), r#"["file"]"#);
    let schemas = json.settings["json"]["schemas"].as_array().unwrap();
    assert!(schemas.len() >= 8);
    for schema in schemas {
        let url = schema["url"].as_str().unwrap();
        assert!(json.contents.keys().any(|prefix| url.starts_with(prefix.as_str())), "{url}");
    }
    let tsconfig = std::path::Path::new("/p/tsconfig.json");
    assert_eq!(json.language_id("json", tsconfig), "jsonc");
    assert_eq!(json.bundle.as_deref(), Some("vscode-langservers-extracted"));
}
