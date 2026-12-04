use super::*;

fn source(module: &str, file: &str, text: &str) -> Source {
    let module = format!("crates/modules/{module}");
    Source { path: format!("{module}/src/{file}"), module, text: text.to_owned() }
}

#[test]
fn modules_that_stay_apart_are_fine() {
    let sources = [
        source(
            "a/one",
            "lib.rs",
            r#"const X: CommandId = CommandId("one.open"); include_str!("../data/x");"#,
        ),
        source(
            "a/two",
            "lib.rs",
            r#"const Y: CommandId = CommandId("two.open"); depends_on: &[],"#,
        ),
    ];
    assert_eq!(violations(&sources), Vec::<String>::new());
}

#[test]
fn a_dependency_a_foreign_file_and_a_foreign_id_are_each_said() {
    let sources = [
        source(
            "a/one",
            "lib.rs",
            r#"const X: CommandId = CommandId("one.open"); pub const EXTENSION: &str = "view-one";"#,
        ),
        source("a/two", "lib.rs", r#"depends_on: &["one"],"#),
        source("a/three", "lib.rs", r#"include_str!("../../one/queries/x.scm")"#),
        source("a/four", "lib.rs", r#"run("one.open"); open("view-one");"#),
    ];
    let found = violations(&sources);
    assert_eq!(found.len(), 4, "{found:?}");
    assert!(found[0].contains("names `one.open`") && found[1].contains("names `view-one`"));
    assert!(found[2].contains("reads another module's file crates/modules/a/one/queries/x.scm"));
    assert!(found[3].contains("depends_on"));
}

/// Every crate under `crates/modules` is read as its module's: an agent three deep, a crate of
/// several in a family's `infra/`; a crate's tests aren't.
#[test]
fn every_crate_of_a_family_is_read_as_its_module_s() {
    let root = std::env::temp_dir().join(format!("coupling-{}", std::process::id()));
    kernel::scratch::remove_all(&root);
    let write = |path: &str| {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "").unwrap();
    };
    for crate_dir in [
        "crates/modules/ai/agents/claude",
        "crates/modules/http/client",
        "crates/modules/http/client/infra/transport",
    ] {
        write(&format!("{crate_dir}/Cargo.toml"));
        write(&format!("{crate_dir}/src/lib.rs"));
    }
    write("crates/modules/http/client/tests/unit/lib.rs");
    let read: Vec<(String, String)> =
        read_sources(&root).into_iter().map(|s| (s.module, s.path)).collect();
    assert_eq!(
        read,
        [
            (
                "crates/modules/ai/agents/claude".to_owned(),
                "crates/modules/ai/agents/claude/src/lib.rs".to_owned()
            ),
            (
                "crates/modules/http/client".to_owned(),
                "crates/modules/http/client/infra/transport/src/lib.rs".to_owned()
            ),
            (
                "crates/modules/http/client".to_owned(),
                "crates/modules/http/client/src/lib.rs".to_owned()
            ),
        ]
    );
    kernel::scratch::remove_all(&root);
}
