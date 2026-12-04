//! The sources read from the disk: a file's text; a folder or a missing file, nothing.

use super::*;

static DISK: workbench_model::DiskIo = workbench_model::DiskIo::new();

#[test]
fn a_file_is_read_and_counted() {
    let dir = std::env::temp_dir().join(format!("canvas-sources-{:x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.php"), "<?php").unwrap();
    let sources = LocalSources { disk: &DISK };
    assert_eq!(sources.read(&dir.join("a.php")).as_deref(), Some("<?php"));
    assert_eq!(sources.read(&dir), None, "a folder");
    assert_eq!(sources.read(&dir.join("gone.php")), None);
    kernel::scratch::remove_all(&dir);
}
