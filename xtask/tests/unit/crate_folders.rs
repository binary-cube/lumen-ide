use super::*;

#[test]
fn a_folder_is_its_package_or_its_package_without_the_groups_prefix() {
    assert!(fits("languages", "php", "lang-php"));
    assert!(fits("code", "intelligence", "code-intelligence"));
    assert!(fits("database", "console", "database-console"));
    assert!(fits("infra", "lsp-client", "lsp-client"));
    assert!(!fits("editing", "lsp", "language-servers"));
    assert!(!fits("terminal", "terminal", "terminal-panel"));
}

#[test]
fn a_misnamed_folder_and_an_eighth_top_folder_are_said() {
    let crates = vec![
        ("modules/languages/php".to_owned(), "lang-php".to_owned()),
        // A module's own domain and infrastructure: named by their role.
        ("modules/system/profiler/domain".to_owned(), "profiling".to_owned()),
        ("modules/system/profiler/infra".to_owned(), "profiling-collect".to_owned()),
        ("modules/editing/lsp".to_owned(), "language-servers".to_owned()),
    ];
    let top = vec!["app".to_owned(), "tools".to_owned()];
    let found = violations(&crates, &top);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("crates/tools:"));
    assert!(found[1].starts_with("crates/modules/editing/lsp:"));
}
