use super::*;

fn file(path: &str, family: Option<&str>, names: &[&str]) -> File {
    File {
        path: path.into(),
        family: family.map(str::to_owned),
        names: names.iter().map(|n| (*n).to_owned()).collect(),
    }
}

/// Outside a module's family, its folder (or the modules' folder) named: refused; its own
/// files, its group's shared crates and paths elsewhere are fine.
#[test]
fn only_a_module_s_own_family_names_its_files() {
    let php = "crates/modules/languages/php";
    let reads = file(
        "crates/platform/code/lsp/infra/lsp-client/tests/unit/spec.rs",
        None,
        &["crates/modules/languages/php/data/servers.toml"],
    );
    let found = violations(&[reads]);
    assert!(found.len() == 1 && found[0].contains(php), "{found:?}");
    let walks = file("crates/app/app/tests/unit/modules.rs", None, &["crates/modules"]);
    assert!(violations(&[walks])[0].contains("the modules' folder"));
    let own = file(
        "crates/modules/languages/php/domain/src/lib.rs",
        Some(php),
        &["crates/modules/languages/php/data/stubs.txt"],
    );
    let editor = "crates/modules/diagrams/diagram-editor";
    let shared = file(
        "crates/modules/diagrams/diagram-editor/tests/unit/view.rs",
        Some(editor),
        &["crates/modules/diagrams/shared/diagram-model/tests/data/flow.drawio"],
    );
    let elsewhere = file("crates/kernel/kernel/build.rs", None, &["brand.toml"]);
    assert!(violations(&[own, shared, elsewhere]).is_empty());
}

/// Another module's folder, from a module: refused too.
#[test]
fn a_module_never_names_another_s_files() {
    let reads = file(
        "crates/modules/languages/css/tests/unit/lib.rs",
        Some("crates/modules/languages/css"),
        &["crates/modules/languages/html/data/language-servers.toml"],
    );
    let found = violations(&[reads]);
    assert!(found.len() == 1 && found[0].contains("crates/modules/languages/html"), "{found:?}");
}

/// A relative path is resolved where it is on disk: against the file's folder, or its
/// crate's (a manifest's folder joined before it).
#[test]
fn a_path_is_resolved_where_it_is() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let names = named(
        &root,
        ("xtask/tests/unit/module_files.rs", "xtask"),
        r#"join("/../brand.toml") include_str!("../../../brand.toml")"#,
    );
    assert_eq!(names, ["brand.toml", "brand.toml"]);
}
