use super::*;

#[test]
fn markers_and_names() {
    assert_eq!(comment_marker("// language=JSON"), Some("json".into()));
    assert_eq!(comment_marker("/* language=yaml */"), Some("yaml".into()));
    assert_eq!(comment_marker("// nimic"), None);
}

/// The names its languages' modules give: what a heredoc or a code block may call them.
fn named() -> crate::Grammars {
    let mut grammars = crate::Grammars::default();
    grammars.alias(&LanguageId::new("javascript"), &["js"]);
    grammars.alias(&LanguageId::new("sql"), &["pgsql", "mysql", "sqlite", "postgres"]);
    grammars.alias(&LanguageId::new("bash"), &["sh", "zsh"]);
    grammars.alias(&LanguageId::new("typescript"), &["ts"]);
    grammars.alias(&LanguageId::new("markdown"), &["md"]);
    grammars.alias(&LanguageId::new("json"), &["jsonc"]);
    grammars
}

#[test]
fn a_language_is_found_by_its_id_or_an_alias_without_case() {
    let grammars = named();
    assert_eq!(grammars.named("JS").as_str(), "javascript");
    assert_eq!(grammars.named("HTML").as_str(), "html");
    for label in ["SQL", "PGSQL", "MySQL", "SQLITE", "postgres"] {
        assert_eq!(grammars.named(label).as_str(), "sql", "{label}");
    }
}

/// A Markdown code block's short names reach their languages.
#[test]
fn a_code_block_s_short_names_reach_their_languages() {
    for (label, language) in [
        ("sh", "bash"),
        ("zsh", "bash"),
        ("ts", "typescript"),
        ("md", "markdown"),
        ("jsonc", "json"),
    ] {
        assert_eq!(named().named(label).as_str(), language, "{label}");
    }
}
