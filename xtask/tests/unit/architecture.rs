use super::*;

fn real() -> Architecture {
    Architecture::read(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()).unwrap()
}

#[test]
fn every_crate_folder_finds_its_layer_the_first_match_winning() {
    let a = real();
    let layer = |dir: &str| a.layer_of(dir).map(|l| l.name.as_str());
    assert_eq!(layer("crates/platform/code/document/domain"), Some("domain"));
    assert_eq!(layer("crates/platform/ui/render/render-api"), Some("render-api"));
    assert_eq!(layer("crates/platform/ui/render/render-wgpu"), Some("render-driver"));
    assert_eq!(layer("crates/platform/ui/render/icons"), Some("text"));
    assert_eq!(layer("crates/modules/editing/emmet"), Some("module"));
    assert_eq!(layer("crates/platform/system/process/infra/process"), Some("infra-shared"));
    assert_eq!(layer("crates/platform/code/indexing/infra/indexer"), Some("infra"));
    assert_eq!(layer("crates/kernel/reactive"), Some("domain"));
    assert_eq!(layer("crates/kernel/kernel"), Some("kernel"));
    assert_eq!(layer("crates/elsewhere/x"), None);
}

#[test]
fn modules_may_never_use_modules() {
    let a = real();
    assert!(!a.layer("module").unwrap().may_use.as_ref().unwrap().contains(&"module".to_owned()));
    assert!(a.module_may_use("anything", "fs-local"));
    assert!(a.module_may_use("indexing", "embed") && !a.module_may_use("relax", "embed"));
}

#[test]
fn a_rule_naming_a_layer_that_doesnt_exist_is_refused() {
    let text = "[[layer]]\nname = \"a\"\npaths = [\"a\"]\nmay_use = [\"b\"]\n";
    assert!(Architecture::parse(text).unwrap_err().contains("`b`"));
}

/// A layer may take another's external crates (`externals_of`), and the host's zone is every
/// list of `[host_zone]` together.
#[test]
fn externals_of_and_the_host_zone_are_read() {
    let rules = Architecture::parse(
        r#"
[[layer]]
name = "domain"
paths = ["crates/domain/*/*"]
external = ["serde"]

[[layer]]
name = "module-domain"
paths = ["crates/modules/*/*/domain"]
externals_of = "domain"

[[layer]]
name = "module"
paths = ["crates/modules/*/*", "crates/modules/*/*/*"]

[host_zone]
drawing = ["ui-components"]
coordination = ["kernel", "reactive"]
"#,
    )
    .expect("read");
    let own = rules.layer_of("crates/modules/system/profiler/domain").expect("a layer");
    assert_eq!(
        (own.name.as_str(), own.external.as_deref()),
        ("module-domain", Some(&["serde".to_owned()][..]))
    );
    assert_eq!(
        rules.layer_of("crates/modules/system/profiler").map(|l| l.name.as_str()),
        Some("module")
    );
    let mut zone = rules.host_zone.clone();
    zone.sort();
    assert_eq!(zone, ["kernel", "reactive", "ui-components"]);
}
