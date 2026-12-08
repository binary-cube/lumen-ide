use super::*;

#[test]
fn a_folder_s_files_are_read_within_their_limits() {
    let scratch = kernel::Scratch::new("files-bounded");
    let dir = scratch.path();
    std::fs::write(dir.join("b.toml"), "b").unwrap();
    std::fs::write(dir.join("a.toml"), "a").unwrap();
    std::fs::write(dir.join("c.toml"), "long text").unwrap();
    std::fs::write(dir.join("d.toml"), [0xff, 0xfe]).unwrap();
    std::fs::write(dir.join("other.txt"), "x").unwrap();
    std::fs::create_dir(dir.join("e.toml")).unwrap();
    let read = files_of(dir, ("toml", 10, 4));
    let names: Vec<String> = read.iter().map(|(p, _)| kernel::paths::file_name(p)).collect();
    assert_eq!(names, ["a.toml", "b.toml", "c.toml", "d.toml"], "files of its kind, in order");
    assert_eq!(read[0].1, Read::Text("a".into()));
    assert_eq!(read[2].1, Read::TooLong);
    assert_eq!(read[3].1, Read::NotText);
    assert_eq!(files_of(dir, ("toml", 2, 4)).len(), 2, "at most so many");
    assert!(files_of(&dir.join("missing"), ("toml", 2, 4)).is_empty());
}

#[cfg(unix)]
#[test]
fn a_link_to_elsewhere_is_left_out() {
    let scratch = kernel::Scratch::new("files-bounded-link");
    let dir = scratch.path();
    std::fs::write(dir.join("outside.txt"), "secret").unwrap();
    std::os::unix::fs::symlink(dir.join("outside.txt"), dir.join("link.toml")).unwrap();
    assert!(files_of(dir, ("toml", 10, 100)).is_empty());
}

#[test]
fn one_file_is_read_within_its_limit() {
    let scratch = kernel::Scratch::new("files-bounded-one");
    let path = scratch.path().join("a.toml");
    std::fs::write(&path, "abc").unwrap();
    assert_eq!(file(&path, 3), Read::Text("abc".into()));
    assert_eq!(file(&path, 2), Read::TooLong);
    assert_eq!(file(&scratch.path().join("gone"), 2), Read::NotText);
}
