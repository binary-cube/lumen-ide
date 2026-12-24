use super::*;

#[test]
fn each_place_s_files_are_read_from_its_folder() {
    let scratch = kernel::Scratch::new("code-templates-store");
    let root = scratch.path().join("site");
    let config = scratch.path().join("config");
    let store = FsStore::new(Some(&root), Some(config.clone()));
    let own = store.project.clone().unwrap();
    std::fs::create_dir_all(&own).unwrap();
    std::fs::create_dir_all(config.join(DIR)).unwrap();
    std::fs::write(own.join("html.toml"), "[[template]]").unwrap();
    std::fs::write(own.join("notes.txt"), "not one").unwrap();
    std::fs::write(own.join("bad.toml"), [0xff]).unwrap();
    std::fs::write(config.join(DIR).join("mine.toml"), "").unwrap();
    let (files, problems) = store.files(Scope::Project);
    assert_eq!(files, [("html.toml".to_owned(), "[[template]]".to_owned())]);
    assert_eq!(problems.len(), 1, "not text: said");
    assert_eq!(store.files(Scope::Global).0.len(), 1);
    assert!(store.files(Scope::BuiltIn).0.is_empty());
    assert!(FsStore::default().files(Scope::Project).0.is_empty(), "no project");
}

#[test]
fn a_file_is_written_and_taken_away_only_where_it_belongs() {
    let scratch = kernel::Scratch::new("code-templates-write");
    let root = scratch.path().join("site");
    std::fs::create_dir_all(&root).unwrap();
    let config = scratch.path().join("config");
    let store = FsStore::new(Some(&root), Some(config.clone()));
    store.write(Scope::Project, TemplateFile { name: "html.toml", text: "x" }).unwrap();
    store.write(Scope::Global, TemplateFile { name: "all.toml", text: "y" }).unwrap();
    assert_eq!(
        std::fs::read_to_string(store.project.clone().unwrap().join("html.toml")).unwrap(),
        "x"
    );
    assert_eq!(std::fs::read_to_string(config.join(DIR).join("all.toml")).unwrap(), "y");
    for bad in ["../x.toml", ".hidden.toml", "a/b.toml", "x.txt", ""] {
        assert!(
            store.write(Scope::Global, TemplateFile { name: bad, text: "z" }).is_err(),
            "{bad}"
        );
    }
    assert!(store.write(Scope::BuiltIn, TemplateFile { name: "x.toml", text: "z" }).is_err());
    store.remove(Scope::Project, "html.toml").unwrap();
    store.remove(Scope::Project, "html.toml").unwrap();
    assert!(store.files(Scope::Project).0.is_empty());
    // The project gone: its data folder isn't made again.
    std::fs::remove_dir_all(&root).unwrap();
    assert!(store.write(Scope::Project, TemplateFile { name: "html.toml", text: "x" }).is_err());
    assert!(!root.exists());
}

#[test]
fn a_file_given_is_read_within_the_limits_and_exported_over() {
    let scratch = kernel::Scratch::new("code-templates-given");
    let store = FsStore::default();
    let path = scratch.path().join("shared.toml");
    store.write_given(&path, "[[template]]").unwrap();
    store.write_given(&path, "[[template]]\n").unwrap();
    assert_eq!(store.read_given(&path).unwrap(), "[[template]]\n");
    std::fs::write(&path, [0xff, 0xfe]).unwrap();
    assert!(store.read_given(&path).is_err(), "not text");
    let long = "x".repeat(code_intelligence::templates::MAX_FILE + 1);
    std::fs::write(&path, long).unwrap();
    assert!(store.read_given(&path).is_err(), "too long");
    assert!(store.read_given(&scratch.path().join("missing.toml")).is_err());
}
