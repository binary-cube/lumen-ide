//! The files on the local disk: written whole in a folder made first, read back, a head.

use super::*;

#[test]
fn a_file_is_written_whole_and_read_back() {
    let dir = std::env::temp_dir().join(format!("http-files-{}", std::process::id()));
    let path = dir.join("new/api.http");
    LocalFiles.write(&path, b"GET https://e.com\n").unwrap();
    assert_eq!(LocalFiles.read_text(&path).as_deref(), Some("GET https://e.com\n"));
    assert_eq!(LocalFiles.read_head(&path, 3), b"GET");
    assert!(!LocalFiles.ignore_private(&dir), "not a repository");
    let _ = std::fs::remove_dir_all(dir);
}
