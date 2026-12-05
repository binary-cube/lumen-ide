use super::*;

#[test]
fn lists_files_and_directories() {
    let dir = std::env::temp_dir().join(format!("fs-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("a.php"), "<?php").unwrap();

    let mut entries = LocalFileSystem.read_dir(&dir).unwrap();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(
        entries,
        vec![DirEntry::new("a.php", NodeKind::File), DirEntry::new("sub", NodeKind::Directory)]
    );
    assert_eq!(LocalFileSystem.read_file(&dir.join("a.php")).unwrap(), b"<?php");
    assert_eq!(LocalFileSystem.kind(&dir.join("a.php")), Some(NodeKind::File));
    assert_eq!(LocalFileSystem.kind(&dir.join("sub")), Some(NodeKind::Directory));
    assert_eq!(LocalFileSystem.kind(&dir.join("none")), None);
    assert_eq!(LocalFileSystem.stamp(&dir.join("a.php")).map(|(len, _)| len), Some(5));
    assert_eq!(LocalFileSystem.stamp(&dir.join("none")), None);
    assert!(LocalFileSystem.canonical(&dir.join("sub/../a.php")).unwrap().ends_with("a.php"));

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn atomic_write_replaces_contents_and_leaves_no_temp_file() {
    let dir = std::env::temp_dir().join(format!("save-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("x.php");
    std::fs::write(&file, "old").unwrap();

    DocumentStorage::write(&LocalFileSystem, &file, b"new").unwrap();

    assert_eq!(std::fs::read(&file).unwrap(), b"new");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn folders_are_copied_and_moved_whole() {
    let dir = std::env::temp_dir().join(format!("fs-copy-{}", std::process::id()));
    kernel::scratch::remove_all(&dir);
    std::fs::create_dir_all(dir.join("src/sub")).unwrap();
    std::fs::write(dir.join("src/a.txt"), "a").unwrap();
    std::fs::write(dir.join("src/sub/b.txt"), "b").unwrap();
    assert_eq!(measure(&dir.join("src")), (2, 2));
    let mut seen = 0;
    copy_recursive_with((&dir.join("src"), &dir.join("copy")), (&mut |b| seen += b, &|| false))
        .unwrap();
    assert_eq!(seen, 2);
    assert_eq!(std::fs::read_to_string(dir.join("copy/sub/b.txt")).unwrap(), "b");
    assert!(dir.join("src/a.txt").exists(), "a copy leaves the original");
    move_entry(&dir.join("copy"), &dir.join("moved")).unwrap();
    assert!(!dir.join("copy").exists() && dir.join("moved/a.txt").exists());
    assert!(move_entry(&dir.join("src"), &dir.join("moved")).is_err(), "not over an existing one");
    kernel::scratch::remove_all(&dir);
}

/// A link to a parent folder is copied and measured as a link: never followed (it would
/// never end).
#[cfg(unix)]
#[test]
fn links_are_never_followed() {
    let dir = std::env::temp_dir().join(format!("fs-local-links-{}", std::process::id()));
    kernel::scratch::remove_all(&dir);
    let from = dir.join("from");
    std::fs::create_dir_all(from.join("sub")).unwrap();
    std::fs::write(from.join("sub/a.txt"), "abc").unwrap();
    std::os::unix::fs::symlink("..", from.join("sub/up")).unwrap();
    let (files, _) = measure(&from);
    assert_eq!(files, 2, "the file and the link");
    let to = dir.join("to");
    copy_recursive(&from, &to).unwrap();
    assert_eq!(std::fs::read_to_string(to.join("sub/a.txt")).unwrap(), "abc");
    assert!(std::fs::symlink_metadata(to.join("sub/up")).unwrap().file_type().is_symlink());
    kernel::scratch::remove_all(&dir);
}

/// Saving through a link writes the file it points to: the link stays a link.
#[cfg(unix)]
#[test]
fn saving_through_a_link_keeps_the_link() {
    let dir = std::env::temp_dir().join(format!("fs-local-save-link-{}", std::process::id()));
    kernel::scratch::remove_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("real.php"), "old").unwrap();
    std::os::unix::fs::symlink("real.php", dir.join("link.php")).unwrap();
    LocalFileSystem.write(&dir.join("link.php"), b"new").unwrap();
    assert!(std::fs::symlink_metadata(dir.join("link.php")).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(dir.join("real.php")).unwrap(), "new");
    kernel::scratch::remove_all(&dir);
}

/// A private file (`.env`, a key) stays private through a save: its permissions are the new
/// file's from the moment it exists.
#[cfg(unix)]
#[test]
fn a_private_file_stays_private_when_saved() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = std::env::temp_dir().join(format!("fs-local-private-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(".env");
    std::fs::write(&file, "A=1").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    LocalFileSystem.write(&file, b"A=2").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "A=2");
    let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
    assert_eq!(left.len(), 1, "no temporary file left");
    kernel::scratch::remove_all(&dir);
}

/// Only the case changes: the same entry, renamed (on a disk ignoring case it "exists").
#[test]
fn a_change_of_case_is_a_rename() {
    let dir = std::env::temp_dir().join(format!("fs-local-case-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (from, to) = (dir.join("userservice.php"), dir.join("UserService.php"));
    std::fs::write(&from, "<?php").unwrap();
    assert!(!is_taken(&from, &to));
    move_entry(&from, &to).unwrap();
    let names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["UserService.php"]);
    std::fs::write(dir.join("other.php"), "").unwrap();
    assert!(is_taken(&to, &dir.join("other.php")), "another file is taken");
    kernel::scratch::remove_all(&dir);
}

/// A file without write permission (the read-only attribute on Windows) is read-only; a
/// writable one, a folder or a missing file isn't.
#[test]
fn read_only_files_are_found() {
    let dir = std::env::temp_dir().join(format!("fs-local-ro-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("locked.txt");
    std::fs::write(&file, "x").unwrap();
    assert!(!LocalFileSystem.read_only(&file));
    let mut permissions = std::fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&file, permissions.clone()).unwrap();
    // Root writes anything (a container's tests): nothing to check there.
    let writable_anyway = std::fs::OpenOptions::new().append(true).open(&file).is_ok();
    assert!(writable_anyway || LocalFileSystem.read_only(&file));
    assert!(!LocalFileSystem.read_only(&dir));
    assert!(!LocalFileSystem.read_only(&dir.join("missing.txt")));
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    std::fs::set_permissions(&file, permissions).unwrap();
    assert!(!LocalFileSystem.read_only(&file));
    kernel::scratch::remove_all(&dir);
}

/// A file written as its bytes are made, over the file a map holds: the map still reads
/// what it had, the file has the new bytes (Windows too: a mapped file can be replaced).
#[test]
fn a_mapped_file_is_replaced_by_a_streamed_write() {
    let held = kernel::Scratch::new("fs-streamed");
    let path = held.join("big.log");
    std::fs::write(&path, b"old text\n").unwrap();
    let fs = LocalFileSystem;
    let mapped = DocumentStorage::map(&fs, &path).unwrap().unwrap();
    let mut fill = |to: &mut dyn io::Write| {
        to.write_all(b"new ")?;
        to.write_all(b"text\n")
    };
    fs.write_with(&path, &mut fill).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"new text\n");
    assert_eq!(mapped.bytes(), b"old text\n");
    let left: Vec<_> = std::fs::read_dir(&*held).unwrap().collect();
    assert_eq!(left.len(), 1, "no temporary file left");
}

/// A mapped file made shorter by another program (a log rotated by truncation) is read only
/// as far as it goes once its length is looked at again: its gone pages are never touched.
/// Unix only: Windows refuses to shorten a mapped file.
#[cfg(unix)]
#[test]
fn a_mapped_file_made_shorter_is_read_as_far_as_it_goes() {
    let held = kernel::Scratch::new("fs-truncated");
    let path = held.join("rotated.log");
    std::fs::write(&path, "line\n".repeat(10_000)).unwrap();
    let mapped = DocumentStorage::map(&LocalFileSystem, &path).unwrap().unwrap();
    assert_eq!(mapped.bytes().len(), 50_000);
    std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(10).unwrap();
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(5))
        .saying(|| format!("its length looked at again: {}", mapped.bytes().len()))
        .surely(|| mapped.bytes().len() == 10);
    assert_eq!(mapped.bytes(), b"line\nline\n");
}

/// A converted text reads as converted, and its file goes with it.
#[test]
fn a_converted_text_is_mapped_and_removed() {
    let held = kernel::Scratch::new("fs-converted");
    let path = held.join("crlf.log");
    std::fs::write(&path, b"a\r\nb\r\n").unwrap();
    let fs = LocalFileSystem;
    let mut converter = document::Converter::new(document::Encoding::Utf8);
    let mut convert =
        |input: &[u8], last: bool, out: &mut Vec<u8>| converter.feed(input, last, out);
    let converted = fs.map_converted(&path, &mut convert).unwrap().unwrap();
    assert_eq!(converted.bytes(), b"a\nb\n");
    let mine = format!("converted-text-{}-", std::process::id());
    let ours = || {
        std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(&mine))
            .count()
    };
    drop(converted);
    assert_eq!(ours(), 0, "its file gone with it");
}

/// What a large file costs here (release: `cargo test -p fs-local --release --lib --
/// --ignored --nocapture costs`; `EDITOR_LARGE_MB` its size, 500 by default): opened as it
/// lies and converted (`\r\n` lines), saved a piece at a time, a log written on followed.
#[test]
#[ignore = "a measurement, not a check"]
fn costs_of_a_large_file() {
    let mb: usize =
        std::env::var("EDITOR_LARGE_MB").ok().and_then(|v| v.parse().ok()).unwrap_or(500);
    let held = kernel::Scratch::new("fs-costs");
    let line = "2026-12-05 12:00:00.123 INFO request served path=/api/items status=200 ms=12";
    let lines = mb * 1024 * 1024 / (line.len() + 1);
    let fs = LocalFileSystem;
    for (name, end) in [("lf.log", "\n"), ("crlf.log", "\r\n")] {
        let path = held.join(name);
        std::fs::write(&path, format!("{line}{end}").repeat(lines)).unwrap();
        let started = kernel::time::now();
        let mut doc = document::open_document(&path, &fs).unwrap();
        let opened = kernel::time::since(started);
        doc.apply(document::Transaction::single(0..0, "x"), None, document::EditKind::Typing);
        let started = kernel::time::now();
        document::prepare_save(&mut doc, None).unwrap().write_to(&fs).unwrap();
        let saved = kernel::time::since(started);
        println!(
            "{name} {mb} MB: opened {opened:?}, saved {saved:?}, held {} KB",
            doc.buffer().held() / 1024
        );
    }
    let path = held.join("lf.log");
    let doc = document::open_document(&path, &fs).unwrap();
    {
        use std::io::Write as _;
        let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(format!("{line}\n").repeat(1000).as_bytes()).unwrap();
    }
    let started = kernel::time::now();
    let source = DocumentStorage::map(&fs, &path).unwrap().unwrap();
    let grown = doc.buffer().grown(source).unwrap().unwrap();
    println!(
        "grown by 1000 lines: {:?} ({} lines)",
        kernel::time::since(started),
        grown.line_count()
    );
}
