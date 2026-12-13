use super::*;

/// The stacks of the hangs before are kept beside the newest's, the oldest let go.
#[test]
fn the_last_hangs_stacks_are_kept() {
    let dir = kernel::Scratch::new("hangs");
    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).ok();
    for hang in 1..=6 {
        keep_previous(dir.path());
        std::fs::write(dir.path().join("hang.txt"), hang.to_string()).unwrap();
    }
    let kept = ["hang.txt", "hang-1.txt", "hang-2.txt", "hang-3.txt", "hang-4.txt"].map(read);
    assert_eq!(kept.map(|k| k.unwrap_or_default()), ["6", "5", "4", "3", ""]);
}
