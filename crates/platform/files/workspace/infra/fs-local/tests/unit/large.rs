use super::*;

/// The converted texts other processes left are removed once old enough, this process's,
/// a recent one (maybe another instance's at work) and every other file kept.
#[test]
fn the_converted_texts_left_by_other_processes_are_removed() {
    let held = kernel::Scratch::new("fs-converted-left");
    let own = std::process::id();
    let other = own.wrapping_add(1);
    let left = held.join(format!("{CONVERTED}{other}-0"));
    let ours = held.join(format!("{CONVERTED}{own}-3"));
    let unrelated = held.join("converted-notes.txt");
    for path in [&left, &ours, &unrelated] {
        std::fs::write(path, b"text").unwrap();
    }
    sweep_converted(&held, (own, std::time::Duration::from_secs(3600)));
    assert!(left.exists(), "a recent one kept: maybe another instance's at work");
    sweep_converted(&held, (own, std::time::Duration::ZERO));
    assert!(!left.exists(), "another process's leftover gone");
    assert!(ours.exists(), "this process's own kept");
    assert!(unrelated.exists(), "another file kept");
}
