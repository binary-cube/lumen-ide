use super::*;

#[test]
fn a_module_is_named_from_its_group_and_name() {
    let module = NewModule::new("tools", "word-count").unwrap();
    assert_eq!(module.dir(), "crates/modules/tools/word-count");
    assert_eq!(module.type_name(), "WordCountModule");
    assert!(NewModule::new("Tools", "x").is_err());
    assert!(NewModule::new("tools", "a--b").is_err());
    let files = module.files();
    let source = &files.iter().find(|(p, _)| *p == "src/lib.rs").unwrap().1;
    assert!(source.contains("ModuleId::new_static(\"tools.word-count\")"));
    assert!(source.contains("pub struct WordCountModule;"));
    assert!(source.contains("i18n::module_texts!();"));
    let en = &files.iter().find(|(p, _)| *p == "locales/en.toml").unwrap().1;
    assert!(en.contains("[word_count]\nname = \"Word count\""));
}

#[test]
fn the_workspace_and_the_list_take_it() {
    let module = NewModule::new("tools", "word-count").unwrap();
    let root = "[workspace]\nmembers = [\n    \"crates/kernel\",\n]\n\n[workspace.dependencies]\nkernel = { path = \"crates/kernel\" }\n\n[workspace.lints]\n";
    let out = module.workspace(root).unwrap();
    assert!(out.contains(
        "    \"crates/kernel\",\n    \"crates/modules/tools/word-count/domain\",\n    \
         \"crates/modules/tools/word-count/infra\",\n    \"crates/modules/tools/word-count\",\n]"
    ));
    assert!(out.contains(
        "kernel = { path = \"crates/kernel\" }\n\
         word-count-domain = { path = \"crates/modules/tools/word-count/domain\" }\n\
         word-count-infra = { path = \"crates/modules/tools/word-count/infra\" }\n\
         word-count = { path = \"crates/modules/tools/word-count\" }\n\n[workspace.lints]"
    ));
    assert!(module.workspace(&out).is_err(), "only once");
    let list = module.listed("[[module]]\npackage = \"a\"\nentry = \"a::A\"\n");
    assert!(list.ends_with(
        "[[module]]\npackage = \"word-count\"\nentry = \"word_count::WordCountModule\"\n"
    ));
}

/// A name another group's package already has: refused (two keys of one name and cargo
/// reads no manifest), before anything is written.
#[test]
fn a_package_name_already_taken_is_refused() {
    let module = NewModule::new("tools", "word-count").unwrap();
    let root = "[workspace]\nmembers = [\n    \"crates/modules/text/word-count\",\n]\n\n[workspace.dependencies]\nword-count = { path = \"crates/modules/text/word-count\" }\n";
    let refused = module.workspace(root).unwrap_err();
    assert!(refused.contains("word-count"), "{refused}");
}

/// Every module is made with its family (plan 104, variant B): a domain crate and an
/// infrastructure crate on it, both taken by the module's own.
#[test]
fn a_module_is_made_with_its_domain_and_infrastructure() {
    let module = NewModule::new("tools", "word-count").unwrap();
    let files = module.files();
    let file = |path: &str| &files.iter().find(|(p, _)| *p == path).unwrap().1;
    assert!(file("domain/Cargo.toml").contains("name = \"word-count-domain\""));
    assert!(file("infra/Cargo.toml").contains("name = \"word-count-infra\""));
    assert!(file("infra/Cargo.toml").contains("word-count-domain.workspace = true"));
    assert!(file("domain/src/lib.rs").starts_with("//! "));
    let own = file("Cargo.toml");
    assert!(own.contains("word-count-domain.workspace = true"));
    assert!(own.contains("word-count-infra.workspace = true"));
    let taken = "[workspace]\nmembers = [\n]\n\n[workspace.dependencies]\nword-count-infra = { path = \"x\" }\n";
    assert!(module.workspace(taken).is_err(), "its family's names are checked too");
}
