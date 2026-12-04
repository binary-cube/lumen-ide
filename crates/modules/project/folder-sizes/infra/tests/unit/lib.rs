use super::*;

/// A folder of its own (removed at the end).
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("folder-sizes-{name}-{}", kernel::id::uuid_text(kernel::id::new_uuid())));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Sizes added up folder by folder, biggest first; a link counts as itself (not followed).
#[test]
fn sizes_add_up_folder_by_folder() {
    let root = scratch("sum");
    std::fs::create_dir_all(root.join("big/inner")).unwrap();
    std::fs::create_dir_all(root.join("small")).unwrap();
    std::fs::write(root.join("big/a.bin"), vec![0u8; 3000]).unwrap();
    std::fs::write(root.join("big/inner/b.bin"), vec![0u8; 2000]).unwrap();
    std::fs::write(root.join("small/c.txt"), vec![0u8; 100]).unwrap();
    std::fs::write(root.join("top.txt"), vec![0u8; 10]).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("big"), root.join("link")).unwrap();
    let progress = Progress::default();
    let node = measure(&root, &progress).unwrap();
    // The link counts as itself (its own length) where there are links.
    #[cfg(unix)]
    let links = link_len(&root);
    #[cfg(not(unix))]
    let links = 0;
    assert_eq!(node.size, 5110 + links);
    assert_eq!(node.children[0].name, "big");
    assert_eq!(node.children[0].size, 5000);
    assert_eq!(node.children[0].files, 2);
    assert_eq!(node.children[0].children[0].name, "a.bin", "biggest first");
    let small = node.children.iter().find(|c| c.name == "small").unwrap();
    assert_eq!((small.size, small.dir), (100, true));
    assert_eq!(progress.files.load(Ordering::Relaxed), node.files);
    kernel::scratch::remove_all(&root);
}

#[cfg(unix)]
fn link_len(root: &Path) -> u64 {
    std::fs::symlink_metadata(root.join("link")).map_or(0, |m| m.len())
}

/// Past the count listed, the smallest entries summed as one; asked to stop, it stops.
#[test]
fn the_smallest_are_summed_and_a_stop_is_heard() {
    let root = scratch("many");
    for i in 0..(FILES_MOST + 5) {
        std::fs::write(root.join(format!("f{i:03}")), vec![0u8; i + 1]).unwrap();
    }
    let node = measure(&root, &Progress::default()).unwrap();
    assert_eq!(node.children.len(), FILES_MOST + 1);
    let other = node.children.iter().find(|c| c.other).unwrap();
    assert_eq!((other.files, other.name.as_str()), (5, "5"));
    assert_eq!(node.files, (FILES_MOST + 5) as u64);
    let stopped = Progress::default();
    stopped.stop.store(true, Ordering::Relaxed);
    assert_eq!(measure(&root, &stopped).unwrap().files, 0);
    assert!(measure(&root.join("missing"), &Progress::default()).is_none());
    kernel::scratch::remove_all(&root);
}

/// Kept and read back; another folder's, or a broken file, isn't taken.
#[test]
fn a_report_is_kept_and_read_back() {
    let storage = std::env::temp_dir()
        .join(format!("folder-sizes-report-{}", kernel::id::uuid_text(kernel::id::new_uuid())));
    let folder = std::path::PathBuf::from("/work/project/vendor");
    let report = Report {
        path: folder.clone(),
        at: 1_700_000_000,
        took_ms: 12,
        partial: false,
        unreadable: 1,
        root: Node { name: "vendor".into(), dir: true, size: 42, files: 3, ..Node::default() },
    };
    save(&storage, &report).unwrap();
    assert_eq!(load(&storage, &folder), Some(report));
    assert_eq!(load(&storage, Path::new("/work/project/other")), None);
    std::fs::write(report_file(&storage, &folder), "{ broken").unwrap();
    assert_eq!(load(&storage, &folder), None);
    kernel::scratch::remove_all(&storage);
}

/// A file measured alone: the root is the file (not a folder), its one slice itself,
/// nothing of its folder; a linked folder at the root is followed (walked as a folder).
#[test]
fn a_file_is_measured_alone() {
    let root = scratch("file");
    std::fs::write(root.join("a.env"), vec![0u8; 120]).unwrap();
    std::fs::write(root.join("other.bin"), vec![0u8; 5000]).unwrap();
    let progress = Progress::default();
    let node = measure(&root.join("a.env"), &progress).unwrap();
    assert_eq!((node.size, node.files, node.dir), (120, 1, false));
    let children: Vec<(&str, u64)> =
        node.children.iter().map(|c| (c.name.as_str(), c.size)).collect();
    assert_eq!(children, [("a.env", 120)]);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&root, root.with_extension("link")).unwrap();
        let linked = measure(&root.with_extension("link"), &Progress::default()).unwrap();
        assert!(linked.dir && linked.size >= 5120, "walked: {linked:?}");
        let _ = std::fs::remove_file(root.with_extension("link"));
    }
    kernel::scratch::remove_all(&root);
}
