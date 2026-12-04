use super::*;
use syntax_ts::Grammars;

#[test]
fn queries_compile() {
    let mut g = Grammars::default();
    g.register(grammar());
    assert_eq!(g.validate(), Vec::<String>::new());
}

#[test]
fn yaml_language_server_is_described_offline() {
    let text = include_str!("../../data/language-servers.toml");
    assert!(text.contains("name = \"yaml-language-server\""));
    assert!(text.contains("schemaStore = { enable = false"), "SchemaStore's catalog never read");
    assert!(text.contains("kubernetesCRDStore = { enable = false }"));
    assert!(text.contains("on-initialized = [\"yaml/registerContentRequest\"]"));
    // Every schema it's given is one the app answers (`contents`).
    let urls: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix('"').and_then(|l| l.split('"').next()))
        .filter(|u| u.ends_with(".json"))
        .collect();
    assert!(urls.len() >= 5, "{urls:?}");
    let prefixes = [
        "https://json.schemastore.org/",
        "https://raw.githubusercontent.com/compose-spec/compose-go/master/schema/",
    ];
    for url in urls {
        assert!(prefixes.iter().any(|p| url.starts_with(p)), "{url}");
    }
}

/// Its servers as described (`SERVERS`), read with the contract's own rules.
fn described() -> Vec<code_intelligence::servers::described::ServerSpec> {
    code_intelligence::servers::described::parse(SERVERS.toml, SERVERS.module).unwrap()
}

/// Its server: asked for its schemas only through the app, which has them all (each under a
/// folder it may read), never from the schema store.
#[test]
fn its_server_is_described() {
    let yaml = described().remove(0);
    assert_eq!(yaml.name, "yaml-language-server");
    assert_eq!(yaml.on_initialized, ["yaml/registerContentRequest"]);
    assert_eq!(yaml.settings["yaml"]["schemaStore"]["enable"].as_bool(), Some(false));
    let schemas = yaml.settings["yaml"]["schemas"].as_object().unwrap();
    assert!(schemas.len() >= 5);
    for url in schemas.keys() {
        assert!(yaml.contents.keys().any(|prefix| url.starts_with(prefix.as_str())), "{url}");
    }
}
