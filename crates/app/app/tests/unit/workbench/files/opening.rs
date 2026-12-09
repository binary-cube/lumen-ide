use std::cell::RefCell;

use super::*;

/// What a reading sent, by kind.
fn kinds(sent: &RefCell<Vec<Opened>>) -> Vec<&'static str> {
    let kind = |o: &Opened| match o {
        Opened::Start(_) => "start",
        Opened::Whole(_) => "whole",
    };
    sent.borrow().iter().map(kind).collect()
}

/// A small file is read whole at once; a large one sends its start only, its whole left to
/// a worker of its own (so the small files read meanwhile never wait behind it), then read
/// with the viewer chosen first.
#[test]
fn a_large_file_s_whole_is_read_apart_from_the_small_ones() {
    let held = kernel::Scratch::new("opening");
    let (small, large) = (held.join("small.txt"), held.join("big.log"));
    std::fs::write(&small, "one\ntwo\n").unwrap();
    let line = "2026-12-05 INFO request served status=200\n";
    std::fs::write(&large, line.repeat(document::MAX_TEXT_LEN as usize / line.len() + 10)).unwrap();
    let disk = fs_local::LocalFileSystem;
    let viewers: Vec<Arc<dyn ui_workbench::ViewerProvider>> = Vec::new();
    let sent = RefCell::new(Vec::new());
    let send = |opened| sent.borrow_mut().push(opened);

    assert!(read_file(&small, (&viewers, &disk), (false, &send)).is_none(), "read here");
    assert_eq!(kinds(&sent), ["whole"]);

    sent.borrow_mut().clear();
    let rest = read_file(&large, (&viewers, &disk), (false, &send));
    assert_eq!(kinds(&sent), ["start"], "only its start here");
    let provider = rest.expect("its whole left to the large files' worker");
    read_whole(&large, (&disk, provider), &send);
    assert_eq!(kinds(&sent), ["start", "whole"]);

    sent.borrow_mut().clear();
    assert!(read_file(&large, (&viewers, &disk), (true, &send)).is_some());
    assert!(kinds(&sent).is_empty(), "its start shown already: not sent again");
}
