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

/// A picture of one pixel (a PNG).
const PIXEL_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0x3F,
    0x00, 0x05, 0xFE, 0x02, 0xFE, 0xA7, 0x35, 0x81, 0x84, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A session reopened reads nothing on the interface's thread: its tabs are there at once,
/// in their order, holding their places (empty, locked); their files come from the worker,
/// each tab then with its text and what it had (pinned, locked by the user), and a session
/// saved meanwhile keeps what they're to be given.
#[test]
fn a_session_s_tabs_hold_their_places_while_their_files_are_read() {
    let (dir, _dir_held) = project("session-places");
    std::fs::write(dir.join("c.png"), PIXEL_PNG).unwrap();
    let mut wb = waking_workbench();
    wb.open_project(&dir).unwrap();
    wb.open_file(&dir.join("a.php")).unwrap();
    wb.tabs[wb.active].pinned = true;
    wb.open_file(&dir.join("b.php")).unwrap();
    assert!(wb.toggle_active_lock());
    wb.open_file(&dir.join("c.png")).unwrap();
    assert!(wb.tabs[wb.active].viewer.is_some(), "a picture shown by its viewer");
    std::fs::write(dir.join("d.txt"), "kept\n").unwrap();
    std::fs::write(dir.join("e.txt"), "gone\n").unwrap();
    wb.open_file(&dir.join("d.txt")).unwrap();
    wb.open_file(&dir.join("e.txt")).unwrap();
    wb.freeze_session();
    // Read-only on disk since; one that can't be read any more (still there).
    let read_only = |p: &Path, mode| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
        }
        #[cfg(not(unix))]
        {
            let mut perms = std::fs::metadata(p).unwrap().permissions();
            perms.set_readonly(mode & 0o200 == 0);
            std::fs::set_permissions(p, perms).unwrap();
        }
    };
    read_only(&dir.join("d.txt"), 0o444);
    if cfg!(unix) {
        read_only(&dir.join("e.txt"), 0o000);
    }
    while wb.tab_count() > 0 {
        wb.close_tab(wb.tab_count() - 1);
    }
    wb.close_project();

    wb.open_project(&dir).unwrap();
    assert!(wb.restore_session());
    let titles: Vec<String> = (0..wb.tab_count()).map(|i| wb.tab_title(i)).collect();
    assert_eq!(titles, ["a.php", "b.php", "c.png", "d.txt", "e.txt"], "their places, at once");
    assert!(wb.tabs.iter().all(|t| t.partial), "nothing read here");
    let session = wb.current_session().expect("a session");
    let locked: Vec<bool> = session.groups.iter().flat_map(|g| &g.tabs).map(|t| t.locked).collect();
    assert_eq!(locked, [false, true, false, false, false], "what they're to be given, kept");
    assert!(eventually(|| {
        wb.poll_opening();
        wb.tabs.iter().all(|t| !t.partial)
    }));
    for (i, name) in ["a.php", "b.php"].into_iter().enumerate() {
        let written = std::fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(wb.tabs[i].doc.buffer().text(), written, "{name}'s text");
        let language = wb.support.languages.detect(&dir.join(name), &written);
        assert_ne!(language, kernel::LanguageId::PLAIN_TEXT);
        assert_eq!(*wb.tabs[i].syntax.language(), language, "{name} in its language");
    }
    let d = wb.tabs.iter().find(|t| t.title() == "d.txt").expect("d.txt's tab");
    assert!(d.locked() && d.disk_read_only, "read-only on disk: locked");
    let e = wb.tabs.iter().any(|t| t.title() == "e.txt");
    // Unreadable: its place goes, quietly (as a file gone since).
    assert_eq!(e, !cfg!(unix), "an unreadable file's place gone");
    if cfg!(unix) {
        read_only(&dir.join("e.txt"), 0o644);
    }
    read_only(&dir.join("d.txt"), 0o644);
    assert!(wb.tabs[0].pinned, "pinned as it was");
    assert!(!wb.tabs[0].locked(), "a.php writable");
    assert!(wb.tabs[1].locked(), "b.php locked as it was");
    assert!(wb.tabs[2].viewer.is_some(), "the picture in its viewer, in its place");
    kernel::scratch::remove_all(&dir);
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

/// A workbench with a waker, as a window has: files shown are read on a worker.
fn waking_workbench() -> Workbench {
    let mut wb = workbench();
    wb.set_waker(Arc::new(|| {}));
    wb
}

/// A file shown is read on a worker: no tab until it's here, then its tab, as `open_file`
/// makes it; shown twice meanwhile, one tab.
#[test]
fn a_file_shown_is_read_on_a_worker() {
    let (dir, _held) = project("show");
    let mut wb = waking_workbench();
    let before = wb.tabs.len();
    wb.show_file(&dir.join("a.php")).unwrap();
    wb.show_file(&dir.join("a.php")).unwrap();
    assert!(eventually(|| {
        wb.poll_opening();
        wb.tabs.len() > before && wb.file_work.opening.is_empty()
    }));
    assert_eq!(wb.tabs.len(), before + 1, "one tab");
    let tab = &wb.tabs[wb.active];
    assert_eq!(tab.doc.buffer().line_text(1), "echo 1;");
    assert!(!tab.partial);
}

/// A log past what's read whole, in a scratch folder: its folder, its path, its lines.
fn large_log(name: &str) -> (kernel::Scratch, PathBuf, usize) {
    let held = kernel::Scratch::new(name);
    let path = crate::workbench::canonical(&held).join("big.log");
    let line = "2026-12-05 INFO request served status=200\n";
    let lines = (document::MAX_TEXT_LEN as usize) / line.len() + 10;
    std::fs::write(&path, line.repeat(lines)).unwrap();
    (held, path, lines)
}

/// How long a large file's work is waited for: seconds of its own (64 MB read, counted or
/// written), queued behind the other tests' large files on their pools' one thread while
/// the process's threads are many.
const LARGE_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// `done` once a large file's work is over ([`LARGE_WAIT`] at most).
fn large_work(done: impl FnMut() -> bool) -> bool {
    kernel::eventually::Wait::up_to(LARGE_WAIT)
        .every(std::time::Duration::from_millis(20))
        .until(done)
}

/// The tab of `path`.
fn tab_of<'a>(wb: &'a Workbench, path: &Path) -> &'a Tab {
    wb.tabs.iter().find(|t| t.doc.path() == Some(path)).expect("its tab")
}

/// A large file is edited as any file, and saved on the worker a piece at a time: the file
/// has the edit, the tab is over the file written (its edits let go), saved.
#[test]
fn a_large_file_is_edited_and_saved() {
    let (_held, path, lines) = large_log("save-large");
    let mut wb = waking_workbench();
    wb.open_file(&path).unwrap();
    let i = wb.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())).unwrap();
    assert!(!wb.tabs[i].locked(), "edited as any file");
    wb.tabs[i].doc.apply(
        document::Transaction::single(0..0, "edited "),
        None,
        document::EditKind::Typing,
    );
    wb.save_tab(i, None).unwrap();
    assert!(large_work(|| {
        wb.poll_saves();
        !tab_of(&wb, &path).doc.is_dirty()
    }));
    let doc = &tab_of(&wb, &path).doc;
    assert!(doc.buffer().is_outside());
    assert_eq!(doc.buffer().line_text(0), "edited 2026-12-05 INFO request served status=200");
    assert!(doc.buffer().typed().next().is_none(), "over the file written, its edits let go");
    let head = std::fs::read(&path).unwrap();
    assert!(head.starts_with(b"edited 2026-12-05 INFO"));
    assert_eq!(head.iter().filter(|&&b| b == b'\n').count(), lines);
}

/// A large file written on by another program (a log) is followed: its new lines shown, a
/// cursor at its end following them.
#[test]
fn a_growing_large_file_is_followed() {
    let (_held, path, lines) = large_log("follow-large");
    let mut wb = waking_workbench();
    wb.open_file(&path).unwrap();
    let i = wb.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())).unwrap();
    let end = wb.tabs[i].doc.buffer().len();
    wb.tabs[i].doc.set_selections(document::Selections::single(document::Selection::cursor(end)));
    {
        use std::io::Write as _;
        let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"one more\nand another\n").unwrap();
    }
    wb.reload_written(std::slice::from_ref(&path));
    assert!(large_work(|| {
        wb.poll_reloads();
        tab_of(&wb, &path).doc.buffer().line_count() == lines + 3
    }));
    let doc = &tab_of(&wb, &path).doc;
    assert_eq!(doc.buffer().line_text(lines + 1), "and another");
    assert_eq!(doc.selections().primary().head, doc.buffer().len(), "the cursor follows");
    assert!(!doc.is_dirty());
}

/// A large file's start is shown first; its whole document (over the file, never read whole)
/// takes that tab's place, the cursor kept.
#[test]
fn a_large_file_shows_its_start_then_the_whole() {
    let held = kernel::Scratch::new("show-large");
    let path = held.join("big.log");
    let line = "2026-12-05 INFO request served status=200\n";
    let lines = (document::MAX_TEXT_LEN as usize) / line.len() + 10;
    std::fs::write(&path, line.repeat(lines)).unwrap();
    let mut wb = waking_workbench();
    wb.show_file(&path).unwrap();
    let mut saw_start = false;
    assert!(large_work(|| {
        wb.poll_opening();
        let tab = wb.tabs.iter().find(|t| t.doc.path().is_some_and(|p| p.ends_with("big.log")));
        saw_start |= tab.is_some_and(|t| t.partial);
        tab.is_some_and(|t| !t.partial)
    }));
    let tab = wb.tabs.iter().find(|t| t.doc.path().is_some_and(|p| p.ends_with("big.log")));
    let tab = tab.expect("its tab");
    assert!(tab.doc.buffer().is_outside(), "over its file");
    assert_eq!(tab.doc.buffer().line_count(), lines + 1);
    assert!(!tab.doc.is_read_only(), "the whole edited as any file");
    // The start, when a poll caught it, was a locked prefix (not asserted: the worker may
    // send both before the first poll).
    let _ = saw_start;
}

/// A large file saved elsewhere (Save As) is written on the worker: while it's written its
/// tab is locked, says so, and its file can't be moved; then the tab is the new file's,
/// unlocked as it was.
#[test]
fn a_large_file_saved_as_is_locked_while_its_written() {
    let (held, path, lines) = large_log("save-as-large");
    let folder = crate::workbench::canonical(&held);
    let target = folder.join("copy.log");
    let mut wb = waking_workbench();
    wb.open_file(&path).unwrap();
    let i = wb.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())).unwrap();
    wb.save_tab(i, Some(target.clone())).unwrap();
    // Under way (or done already: a fast disk); while it is, locked and held.
    if wb.saving.holds(&target) {
        assert!(wb.tabs[i].locked(), "locked while it's written");
        assert_eq!(wb.tab_busy(i), Some("files.busy_saving"));
        assert!(workbench_model::WorkbenchHost::busy(&wb, &folder), "its folder is busy");
        assert!(wb.move_file(&target, &folder.join("moved.log")).is_err(), "not moved meanwhile");
    }
    assert!(large_work(|| {
        wb.poll_saves();
        !wb.saving.holds(&target)
    }));
    let tab = &wb.tabs[i];
    assert_eq!(tab.doc.path(), Some(target.as_path()), "the tab is the new file's");
    assert!(!tab.locked(), "unlocked as it was");
    assert!(!tab.doc.is_dirty());
    assert_eq!(wb.tab_busy(i), None);
    let copied = std::fs::read(&target).unwrap();
    assert_eq!(copied.iter().filter(|&&b| b == b'\n').count(), lines);
}

/// A large file's start (its rest being read) is never written, by hand or on its own: it
/// would put its first lines in the file's place. A place past it waits for the whole.
#[test]
fn a_large_file_s_start_is_never_saved_and_a_place_waits_for_the_whole() {
    let (_held, path, lines) = large_log("partial-large");
    let size = std::fs::metadata(&path).unwrap().len();
    let mut wb = waking_workbench();
    let mut text = TextSystem::new();
    wb.reopen_file(&path).unwrap();
    let i = wb.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())).unwrap();
    assert!(wb.tabs[i].partial, "its start shown, its rest read on the worker");
    assert!(wb.save_tab(i, None).is_err(), "refused");
    assert!(!wb.save_in_background(i), "refused on its own too");
    let far = lines - 5;
    assert!(wb.open_at(&mut text, (&path, place::Place::Line(far))));
    assert!(large_work(|| {
        wb.poll_opening();
        !tab_of(&wb, &path).partial
    }));
    wb.go_to_pending_place(&mut text);
    let doc = &tab_of(&wb, &path).doc;
    assert_eq!(doc.buffer().line_of(doc.selections().primary().head), far, "past its start");
    assert_eq!(std::fs::metadata(&path).unwrap().len(), size, "the file untouched");
}

/// A large file's start closed while its rest is read, then shown again: the whole makes a
/// tab of its own (the click isn't lost).
#[test]
fn a_large_file_closed_at_its_start_opens_again() {
    let (_held, path, _) = large_log("closed-start");
    let mut wb = waking_workbench();
    wb.reopen_file(&path).unwrap();
    let i = wb.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())).unwrap();
    wb.close_tab(i);
    wb.show_file(&path).unwrap();
    assert!(large_work(|| {
        wb.poll_opening();
        wb.tabs.iter().any(|t| t.doc.path() == Some(path.as_path()) && !t.partial)
    }));
}

/// A file read whole that grows past what's read whole (a log written on) is followed over
/// its file, as plain text from then on.
#[test]
fn a_small_file_grown_past_the_limit_is_followed() {
    let held = kernel::Scratch::new("grown-past");
    let path = crate::workbench::canonical(&held).join("app.log");
    std::fs::write(&path, "first\n").unwrap();
    let mut wb = workbench();
    wb.open_file(&path).unwrap();
    assert!(!tab_of(&wb, &path).doc.buffer().is_outside());
    let line = "2026-12-05 INFO request served status=200\n";
    let lines = (document::MAX_TEXT_LEN as usize) / line.len() + 10;
    std::fs::write(&path, format!("first\n{}", line.repeat(lines))).unwrap();
    wb.reload_written(std::slice::from_ref(&path));
    let tab = tab_of(&wb, &path);
    assert!(tab.doc.buffer().is_outside(), "over its file now");
    assert_eq!(tab.doc.buffer().line_count(), lines + 2);
    assert_eq!(*tab.syntax.language(), LanguageId::PLAIN_TEXT);
}

/// Two saves of a large file under way at once (Save As to two places): it's unlocked when
/// the last ends, as it was before both.
#[test]
fn a_large_file_saved_twice_at_once_is_unlocked_after_both() {
    let (held, path, _) = large_log("save-twice");
    let folder = crate::workbench::canonical(&held);
    let mut wb = waking_workbench();
    wb.open_file(&path).unwrap();
    let i = wb.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())).unwrap();
    assert!(wb.save_in_background_to(i, Some(folder.join("one.log"))));
    assert!(wb.save_in_background_to(i, Some(folder.join("two.log"))));
    assert!(wb.tabs[i].locked(), "locked while they're written");
    assert!(large_work(|| {
        wb.poll_saves();
        !wb.saving.holds_doc(wb.tabs[i].doc.id())
    }));
    assert!(!wb.tabs[i].locked(), "unlocked as it was before both");
}
