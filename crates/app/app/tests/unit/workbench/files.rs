use super::*;
use workbench_model::ResourceSource;

#[test]
fn file_urls_are_encoded() {
    assert_eq!(file_url(Path::new("/a b/ș.php")), "file:///a%20b/%C8%99.php");
}

/// A scratch project with two files.
fn project(name: &str) -> (PathBuf, kernel::Scratch) {
    let held = kernel::Scratch::new(&format!("close-project-{name}"));
    let dir = held.to_path_buf();
    std::fs::write(dir.join("a.php"), "<?php\necho 1;\n").unwrap();
    std::fs::write(dir.join("b.php"), "<?php\necho 2;\n").unwrap();
    (crate::workbench::canonical(&dir), held)
}

fn workbench() -> Workbench {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb
}

/// Waits (a few seconds at most) for `done`.
fn eventually(done: impl FnMut() -> bool) -> bool {
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(10))
        .every(std::time::Duration::from_millis(20))
        .until(done)
}

/// The session saved on closing comes back when the project is opened again.
#[test]
fn a_closed_project_reopens_with_its_tabs() {
    let (dir, _dir_held) = project("session");
    let mut wb = workbench();
    wb.open_project(&dir).unwrap();
    wb.open_file(&dir.join("a.php")).unwrap();
    wb.open_file(&dir.join("b.php")).unwrap();
    wb.freeze_session();
    while wb.tab_count() > 0 {
        wb.close_tab(wb.tab_count() - 1);
    }
    wb.close_project();
    assert_eq!(wb.tab_count(), 0);

    wb.open_project(&dir).unwrap();
    assert!(wb.restore_session());
    let titles: Vec<String> = (0..wb.tab_count()).map(|i| wb.tab_title(i)).collect();
    kernel::scratch::remove_all(&dir);
    assert_eq!(titles, ["a.php", "b.php"]);
}

/// The tree's Rename…: a file renamed in its folder takes its open tab along (its title,
/// its path), a folder renamed moves the tabs of the files under it, and a name another
/// entry has is refused, nothing renamed.
#[test]
fn renaming_an_entry_takes_its_tabs_along_and_refuses_a_taken_name() {
    let (dir, _dir_held) = project("rename");
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(dir.join("lib/c.txt"), "c\n").unwrap();
    let mut wb = workbench();
    wb.open_project(&dir).unwrap();
    wb.open_file(&dir.join("a.php")).unwrap();
    wb.open_file(&dir.join("lib/c.txt")).unwrap();

    assert!(wb.rename_entry(&dir.join("b.php"), &dir.join("d.php")), "an unopened file");
    assert!(dir.join("d.php").is_file() && !dir.join("b.php").exists());

    assert!(wb.rename_entry(&dir.join("lib"), &dir.join("src")), "a folder");
    assert!(dir.join("src/c.txt").is_file());
    let paths: Vec<_> = (0..wb.tab_count()).filter_map(|i| wb.tab_path(i)).collect();
    assert!(paths.contains(&dir.join("src/c.txt")), "{paths:?}");

    assert!(!wb.rename_entry(&dir.join("a.php"), &dir.join("d.php")), "taken");
    assert!(dir.join("a.php").is_file());
    kernel::scratch::remove_all(&dir);
}

/// The tests needing a module of their own (plan 109).
#[path = "../../integration/workbench/files.rs"]
mod integration;
