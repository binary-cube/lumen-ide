use super::*;

const LIST_TEXT: &str = r#"
[[module]]
package = "lang-php"
entry = "lang_php::PhpModule"

[[module]]
package = "icon-packs"
entries = ["icon_packs::modules()"]
note = "Its packs, each a module."
"#;

#[test]
fn the_list_is_read_in_order() {
    let entries = parse(LIST_TEXT).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].entry.as_deref(), Some("lang_php::PhpModule"));
    assert_eq!(entries[1].entries, ["icon_packs::modules()"]);
    assert!(parse("[[module]]\npackage = \"a\"\n").is_err(), "an entry needed");
}

#[test]
fn the_registration_puts_each_under_its_feature() {
    let mut entries = parse(LIST_TEXT).unwrap();
    entries[0].group = "languages".into();
    let text = registration(&entries);
    assert!(text.contains(
        "    #[cfg(feature = \"lang-php\")]\n    add(registry, Box::new(lang_php::PhpModule), (\"lang_php\", \"languages\"));"
    ));
    assert!(text.contains("// Its packs, each a module.\n    #[cfg(feature = \"icon-packs\")]\n    for module in icon_packs::modules() {"));
}

#[test]
fn the_manifest_gets_its_blocks_and_keeps_the_rest() {
    let app = "[package]\nname = \"app\"\n\n[dependencies]\nkernel.workspace = true\nlang-php.workspace = true\n\n[features]\nsnapshot = []\n";
    let entries = parse(LIST_TEXT).unwrap();
    let once = manifest(app, &entries).unwrap();
    assert!(once.contains("lang-php = { workspace = true, optional = true }"));
    assert!(!once.contains("lang-php.workspace = true"), "moved into the block");
    assert!(once.contains("kernel.workspace = true"));
    assert!(once.contains("default = [\n    \"lang-php\",\n    \"icon-packs\",\n]"));
    assert!(once.contains("snapshot = []"));
    // Written again: the same.
    assert_eq!(manifest(&once, &entries).unwrap(), once);
}

/// A module with texts of its own has them named under its feature (linked in), one
/// without has nothing more.
#[test]
fn a_module_s_texts_are_named_so_they_are_linked_in() {
    let mut entries = parse(LIST_TEXT).unwrap();
    entries[0].texts = true;
    let text = registration(&entries);
    let lib = entries[0].package.replace('-', "_");
    assert!(text.contains(&format!("    std::hint::black_box({lib}::module_texts());")));
    assert_eq!(text.matches("module_texts()").count(), 1);
}

/// A package's folder, as the workspace names it, its name holding the word `path` too.
#[test]
fn a_package_s_folder_is_found_in_the_workspace() {
    let workspace = "[workspace.dependencies]\npath-marks = { path = \"crates/modules/project/path-marks\" }\nkernel = { path = \"crates/kernel\" }\n";
    assert_eq!(folder(workspace, "path-marks"), Some("crates/modules/project/path-marks"));
    assert_eq!(folder(workspace, "kernel"), Some("crates/kernel"));
    assert_eq!(folder(workspace, "lang-php"), None);
}

/// A module's group is its folder of modules (`crates/modules/<group>/…`); none elsewhere.
#[test]
fn a_module_s_group_is_its_folder_of_modules() {
    assert_eq!(group_of("crates/modules/languages/php"), Some("languages"));
    assert_eq!(group_of("crates/modules/ai/agents/claude"), Some("ai"));
    assert_eq!(group_of("crates/modules/languages"), None);
    assert_eq!(group_of("crates/kernel/kernel"), None);
}

/// A checkout with CRLF endings (Windows) holds the same text as the one made with `\n`.
#[test]
fn the_same_text_whatever_the_line_endings() {
    assert!(same_text("a\r\nb\r\n", "a\nb\n"));
    assert!(same_text("a\nb\n", "a\nb\n"));
    assert!(!same_text("a\r\nc\r\n", "a\nb\n"));
}

/// Every domain (a module's, a shared capability's, the foundation's pure crates) gets the
/// domain's clippy rules and every shared adapter the infrastructure's, written by
/// `generate`; one that differs is said to be out of date.
#[test]
fn every_domain_and_adapter_gets_its_layer_s_clippy_rules() {
    let root = std::env::temp_dir()
        .join(format!("modules-list-{}", kernel::id::uuid_text(kernel::id::new_uuid())));
    let write = |path: &str, text: &str| {
        let at = root.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    };
    write(LIST, "[[module]]\npackage = \"x-mod\"\nentry = \"x_mod::M\"\n");
    write("Cargo.toml", "[workspace.dependencies]\nx-mod = { path = \"crates/modules/sys/x\" }\n");
    write(MANIFEST, "[package]\nname = \"app\"\n\n[dependencies]\n\n[features]\n");
    write(REGISTRATION, "");
    write(DOMAIN_CLIPPY, "# pure\n");
    write(INFRA_CLIPPY, "# pools\n");
    write("crates/modules/sys/x/domain/Cargo.toml", "[package]\nname = \"x-domain\"\n");
    // A shared capability's domain and adapters, the foundation's pure crate and the kernel.
    write("crates/platform/sys/cap/domain/Cargo.toml", "[package]\nname = \"cap\"\n");
    write("crates/platform/sys/cap/infra/a/Cargo.toml", "[package]\nname = \"a\"\n");
    write("crates/kernel/pure/Cargo.toml", "[package]\nname = \"pure\"\n");
    write("crates/kernel/kernel/Cargo.toml", "[package]\nname = \"kernel\"\n");
    generate(&root).unwrap();
    let read = |path: &str| std::fs::read_to_string(root.join(path)).ok();
    let own = "crates/modules/sys/x/domain/clippy.toml";
    assert_eq!(read(own).as_deref(), Some("# pure\n"));
    assert_eq!(read("crates/platform/sys/cap/domain/clippy.toml").as_deref(), Some("# pure\n"));
    assert_eq!(read("crates/platform/sys/cap/infra/clippy.toml").as_deref(), Some("# pools\n"));
    assert_eq!(read("crates/kernel/pure/clippy.toml").as_deref(), Some("# pure\n"));
    assert_eq!(read("crates/kernel/kernel/clippy.toml"), None, "the kernel runs the pools");
    assert!(stale(&root).is_empty(), "{:?}", stale(&root));
    write(own, "# loosened\n");
    let said = stale(&root);
    assert!(said.len() == 1 && said[0].starts_with(own), "{said:?}");
    std::fs::remove_dir_all(&root).unwrap();
}
