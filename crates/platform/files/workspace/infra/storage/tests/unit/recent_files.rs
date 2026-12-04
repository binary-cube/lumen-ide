use super::*;

/// Saved relative to the project (those outside it left out), read back absolute, in order;
/// a project gone isn't made again by a save.
#[test]
fn recent_files_round_trip_relative_to_the_project() {
    let project = kernel::Scratch::new("recent-files");
    let root = project.path().to_path_buf();
    assert!(load(&root).is_empty(), "never saved");
    let files = [root.join("src/a.php"), PathBuf::from("/elsewhere/b.php"), root.join("c.css")];
    save(&root, &files).unwrap();
    assert_eq!(load(&root), [root.join("src/a.php"), root.join("c.css")]);
    drop(project);
    assert!(save(&root, &files).is_err() && !root.exists(), "a project gone stays gone");
}
