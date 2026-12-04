use super::*;

fn status(path: &str, state: FileState) -> FileStatus {
    FileStatus { path: path.to_owned(), state }
}

/// A file the status lists is changed, or new; one it doesn't list has nothing to say; the
/// repository's paths are under its root, which may be above the project's.
#[test]
fn the_status_says_what_a_file_is() {
    let files = [
        status("app/src/A.php", FileState::Modified),
        status("app/src/New.php", FileState::Untracked),
        status("app/src/Gone.php", FileState::Deleted),
    ];
    let lookup = Lookup::new(Path::new("/r"), &files);
    let at = |p: &str| lookup.fact_of(Path::new(p));
    assert_eq!(at("/r/app/src/A.php"), Some(CHANGED));
    assert_eq!(at("/r/app/src/New.php"), Some(UNTRACKED));
    assert_eq!(at("/r/app/src/Gone.php"), Some(CHANGED));
    assert_eq!(at("/r/app/src/Clean.php"), None, "not listed: unchanged");
    assert_eq!(at("/r/app/src/XA.php"), None, "a name that only ends the same isn't the file");
}

/// A path is the repository's whole path: a file elsewhere with the same tail is not the one
/// the status lists, and a file outside the repository has nothing to say.
#[test]
fn only_the_listed_file_itself_gets_its_fact() {
    let files = [status("src/A.php", FileState::Untracked), status("A.php", FileState::Modified)];
    let lookup = Lookup::new(Path::new("/r"), &files);
    assert_eq!(lookup.fact_of(Path::new("/r/app/src/A.php")), None);
    assert_eq!(lookup.fact_of(Path::new("/r/app/A.php")), None);
    assert_eq!(lookup.fact_of(Path::new("/r/src/A.php")), Some(UNTRACKED));
    assert_eq!(lookup.fact_of(Path::new("/elsewhere/src/A.php")), None);
}
