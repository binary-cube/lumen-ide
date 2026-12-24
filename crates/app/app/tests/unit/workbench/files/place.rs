//! A place in a file: found without reading a long line whole, gone to at once in an open
//! file, kept while a file is read on the worker and gone to when it's here.

use super::*;
use kernel::eventually::Wait;
use std::time::Duration;

fn workbench(waking: bool) -> (Workbench, PathBuf) {
    let scratch = kernel::Scratch::new("place");
    let dir = crate::workbench::canonical(&scratch);
    std::fs::write(dir.join("a.php"), "<?php\n    echo 1;\nfn x() {}\n").unwrap();
    std::fs::write(dir.join("b.php"), "<?php\necho 2;\n").unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    if waking {
        wb.set_waker(Arc::new(|| {}));
    }
    (wb, dir)
}

fn cursor(wb: &Workbench) -> usize {
    wb.tabs[wb.active].doc.selections().primary().head
}

#[test]
fn a_place_is_found_in_its_line() {
    let line = format!("  {}", "ab".repeat(400_000));
    let buffer = document::TextBuffer::new(&format!("x\n{line}\nz"));
    let start = buffer.line_start(1);
    assert_eq!(Place::Line(1).offset_in(&buffer), start + 2, "after the indentation");
    assert_eq!(Place::Position(1, 500_000).offset_in(&buffer), start + 500_000, "far");
    assert_eq!(Place::Position(1, usize::MAX).offset_in(&buffer), buffer.line_end(1));
    assert_eq!(Place::Line(99).offset_in(&buffer), buffer.line_start(2), "the last line");
    assert_eq!(Place::Offset(usize::MAX).offset_in(&buffer), buffer.len());
}

/// Without a waker (tests, snapshots): opened here and now, the cursor there when it returns.
#[test]
fn a_place_is_gone_to_at_once_without_a_waker() {
    let (mut wb, dir) = workbench(false);
    let mut text = TextSystem::new();
    assert!(wb.open_at(&mut text, (&dir.join("a.php"), Place::Line(1))));
    assert_eq!(cursor(&wb), "<?php\n    ".len());
    assert!(wb.open_at(&mut text, (&dir.join("a.php"), Place::Position(2, 3))));
    assert_eq!(cursor(&wb), "<?php\n    echo 1;\nfn ".len(), "the active file: at once");
}

/// With a waker: nothing waits, no tab until the file's read; then its tab, the cursor at the
/// place before the next frame. Asked twice while it's read, the latest place wins.
#[test]
fn a_place_waits_for_its_file_to_be_read() {
    let (mut wb, dir) = workbench(true);
    let mut text = TextSystem::new();
    let path = dir.join("a.php");
    let before = wb.tabs.len();
    assert!(wb.open_at(&mut text, (&path, Place::Line(2))));
    assert!(wb.open_at(&mut text, (&path, Place::Line(1))));
    Wait::up_to(Duration::from_secs(10)).saying(|| "the file read".into()).surely(|| {
        wb.poll_opening();
        wb.tabs.len() > before && wb.file_work.opening.is_empty()
    });
    wb.go_to_pending_place(&mut text);
    assert_eq!(wb.tabs[wb.active].doc.path(), Some(path.as_path()));
    assert_eq!(cursor(&wb), "<?php\n    ".len(), "the latest place");
    // Open already: at once, the other file's tab left.
    assert!(wb.open_at(&mut text, (&dir.join("b.php"), Place::Offset(3))));
    Wait::up_to(Duration::from_secs(10)).saying(|| "the second file read".into()).surely(|| {
        wb.poll_opening();
        wb.file_work.opening.is_empty()
    });
    wb.go_to_pending_place(&mut text);
    assert!(wb.open_at(&mut text, (&path, Place::Position(2, 3))));
    assert_eq!(wb.tabs[wb.active].doc.path(), Some(path.as_path()));
    assert_eq!(cursor(&wb), "<?php\n    echo 1;\nfn ".len());
}
