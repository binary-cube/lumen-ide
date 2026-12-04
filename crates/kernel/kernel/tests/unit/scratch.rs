use super::*;

/// A scratch folder is made at once, fresh each time, and gone with what's in it when
/// dropped, a failing test's too.
#[test]
fn a_scratch_folder_is_gone_when_let_go() {
    let first = Scratch::new("scratch-test");
    let second = Scratch::new("scratch-test");
    assert!(first.is_dir() && first.path() != second.path());
    std::fs::create_dir_all(first.join("a/b")).unwrap();
    std::fs::write(first.join("a/b/c.txt"), "x").unwrap();
    let kept = first.path().to_path_buf();
    drop(first);
    assert!(!kept.exists());
    let left = second.path().to_path_buf();
    let fell = std::panic::catch_unwind(move || {
        let _held = second;
        panic!("a failing test");
    });
    assert!(fell.is_err() && !left.exists());
}

/// Earlier processes' folders are swept once old (one running keeps its own); what isn't a
/// test process's is left alone; this process's folder holds its kinds.
#[test]
fn old_process_folders_are_swept() {
    let temp = Scratch::new("sweep");
    std::fs::create_dir_all(temp.join(format!("{PROCESS_PREFIX}1")).join("home")).unwrap();
    std::fs::create_dir_all(temp.join("other")).unwrap();
    sweep(&temp, Duration::from_secs(3600));
    assert!(temp.join(format!("{PROCESS_PREFIX}1")).exists(), "recent: kept");
    sweep(&temp, Duration::ZERO);
    assert!(!temp.join(format!("{PROCESS_PREFIX}1")).exists(), "old: swept");
    assert!(temp.join("other").exists(), "not a test process's: left alone");
    let home = for_process("home");
    assert!(
        home.is_dir() && home.ends_with(format!("{PROCESS_PREFIX}{}/home", std::process::id()))
    );
}
