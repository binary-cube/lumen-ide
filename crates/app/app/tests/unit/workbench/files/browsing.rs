//! Files browsed into their group's provisional tab: one tab for the files browsed one after
//! another, kept when asked for or changed, a browsed read overtaken making no tab.

use super::*;
use kernel::eventually::Wait;
use std::time::Duration;
use ui_workbench::ViewerAction;
use workbench_model::FileOpening;

/// How long a file's read on the worker may take.
const READ: Duration = Duration::from_secs(10);

fn workbench(waking: bool) -> (Workbench, PathBuf) {
    let scratch = kernel::Scratch::new("browsing");
    let dir = crate::workbench::canonical(&scratch);
    for name in ["a.txt", "b.txt", "c.txt"] {
        std::fs::write(dir.join(name), name).unwrap();
    }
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

fn ask(wb: &mut Workbench, asked: FileOpening) {
    wb.viewer_action(&mut TextSystem::new(), ViewerAction::Open(asked));
}

/// The open tabs' file names, the provisional one marked `~`.
fn names(wb: &Workbench) -> Vec<String> {
    wb.tabs
        .iter()
        .map(|t| {
            let name = t.doc.path().and_then(|p| p.file_name()).unwrap_or_default();
            let mark = if t.keeping == Keeping::Provisional { "~" } else { "" };
            format!("{mark}{}", name.to_string_lossy())
        })
        .collect()
}

/// Files browsed take one tab, each the next's place; a file asked for itself gets a tab of
/// its own, and so does one browsed after a provisional tab was kept.
#[test]
fn files_browsed_share_one_tab() {
    let (mut wb, dir) = workbench(false);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    assert_eq!(names(&wb), ["~b.txt"], "b took a's place");
    ask(&mut wb, FileOpening::of(dir.join("a.txt")));
    assert_eq!(names(&wb), ["~b.txt", "a.txt"], "asked for itself: a tab of its own");
    ask(&mut wb, FileOpening::of(dir.join("b.txt")));
    assert_eq!(names(&wb), ["b.txt", "a.txt"], "b asked for: its tab kept");
    ask(&mut wb, FileOpening::of(dir.join("c.txt")).provisional());
    assert_eq!(names(&wb), ["b.txt", "~c.txt", "a.txt"], "beside the active one");
    assert!(wb.keep_tab(1) && !wb.keep_tab(1), "kept once");
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    assert_eq!(names(&wb), ["b.txt", "c.txt", "a.txt"], "shown already: activated");
    assert_eq!(wb.active, 2);
}

/// A provisional tab typed in is kept: the next file browsed gets a tab of its own, the
/// changed one never let go.
#[test]
fn a_changed_provisional_tab_is_kept() {
    let (mut wb, dir) = workbench(false);
    let mut text = TextSystem::new();
    wb.move_focus(Focus::Side(ui_workbench::Dock::Left));
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    assert_eq!(wb.focus.owner, Focus::Side(ui_workbench::Dock::Left), "browsed: the keys stay");
    wb.move_focus(Focus::Editor);
    wb.type_text(&mut text, "x");
    wb.poll_viewers();
    assert_eq!(names(&wb), ["a.txt"]);
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    assert_eq!(names(&wb), ["a.txt", "~b.txt"]);
    assert!(wb.tabs[0].doc.is_dirty(), "the change still there");
}

/// Files browsed faster than they're read: only the last one browsed gets the tab, the
/// reads it overtook make none.
#[test]
fn a_browsed_read_overtaken_makes_no_tab() {
    let (mut wb, dir) = workbench(true);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    Wait::up_to(READ).saying(|| "the reads ended".to_owned()).surely(|| {
        wb.poll_viewers();
        wb.opening_paths().next().is_none()
    });
    assert_eq!(names(&wb), ["~b.txt"]);
}

/// A module asking through the host (`EditorHost::open`) browses the same way.
#[test]
fn a_file_browsed_through_the_host_takes_the_provisional_tab() {
    use workbench_model::EditorHost;
    let (mut wb, dir) = workbench(false);
    assert!(wb.open(FileOpening::of(dir.join("a.txt")).provisional()));
    assert!(wb.open(FileOpening::of(dir.join("b.txt")).at(0, None).provisional()));
    assert_eq!(names(&wb), ["~b.txt"]);
    assert!(wb.going_to.place.is_some(), "its place gone to at the next frame");
}

/// A module asking for a file through the host's shorthand (`open_file`) keeps it: one
/// browsed already leaves the provisional tab.
#[test]
fn a_file_asked_through_the_host_is_kept() {
    use workbench_model::EditorHost;
    let (mut wb, dir) = workbench(false);
    assert!(wb.open(FileOpening::of(dir.join("a.txt")).provisional()));
    assert!(EditorHost::open_file(&mut wb, &dir.join("a.txt")));
    assert_eq!(names(&wb), ["a.txt"], "kept");
}

/// A file browsed then asked for itself while it's read (a double click), then another
/// browsed: the first still gets its tab, kept, the other the provisional one.
#[test]
fn a_file_asked_for_while_read_is_never_overtaken() {
    let (mut wb, dir) = workbench(true);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    ask(&mut wb, FileOpening::of(dir.join("a.txt")));
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    Wait::up_to(READ).saying(|| "the reads ended".to_owned()).surely(|| {
        wb.poll_viewers();
        wb.opening_paths().next().is_none()
    });
    let mut shown = names(&wb);
    shown.sort();
    assert_eq!(shown, ["a.txt", "~b.txt"]);
}

/// Walking a list onto a file open already (pinned, kept): its tab shown, the keys left in
/// the list, so the walk goes on past it.
#[test]
fn a_file_open_already_browsed_leaves_the_keys() {
    let (mut wb, dir) = workbench(false);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")));
    assert!(wb.toggle_pin(0));
    let list = Focus::Side(ui_workbench::Dock::Left);
    wb.move_focus(list);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).glance());
    assert_eq!(wb.focus.owner, list, "the keys stay in the list");
    assert_eq!(names(&wb), ["a.txt"]);
}

/// Waits until no file is being read any more, each read applied.
fn reads_end(wb: &mut Workbench) {
    Wait::up_to(READ).saying(|| "the reads ended".to_owned()).surely(|| {
        wb.poll_viewers();
        wb.opening_paths().next().is_none()
    });
}

/// A file browsed then overtaken, opened another way while it's read (a recent file, a
/// search's result): its tab still comes.
#[test]
fn an_overtaken_read_asked_again_another_way_opens() {
    let (mut wb, dir) = workbench(true);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    wb.show_file(&dir.join("a.txt")).unwrap();
    reads_end(&mut wb);
    let mut shown = names(&wb);
    shown.sort();
    assert_eq!(shown, ["a.txt", "~b.txt"]);
    assert!(wb.file_work.browsing.is_none(), "said only while opening");
}

/// A file browsed, then one open already browsed: the first one's late read makes no tab
/// and never takes the active one away.
#[test]
fn a_late_read_never_takes_the_tab_browsed_since() {
    let (mut wb, dir) = workbench(true);
    ask(&mut wb, FileOpening::of(dir.join("b.txt")));
    reads_end(&mut wb);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    reads_end(&mut wb);
    assert_eq!(names(&wb), ["b.txt"]);
    assert_eq!(wb.active, 0);
}

/// A view changed and not saved (a picture turned).
#[derive(Debug)]
struct Changed;

impl ui_workbench::Viewer for Changed {
    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}
    fn file_view(&self) -> Option<&dyn ui_workbench::FileView> {
        Some(self)
    }
}

impl ui_workbench::FileView for Changed {
    fn is_dirty(&self) -> bool {
        true
    }
}

/// A provisional tab whose view was changed (its text untouched) is kept: the next file
/// browsed never takes its place, its change never lost.
#[test]
fn a_provisional_tab_with_its_view_changed_is_kept() {
    let (mut wb, dir) = workbench(false);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    let kind = ("test", ui_workbench::ViewerKind::Replace);
    let view = TabViewer::new(Box::new(Changed), kind, ViewMode::Preview);
    wb.tabs[0].viewer = Some(view);
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    assert_eq!(names(&wb), ["a.txt", "~b.txt"], "kept, the next one beside it");
}

/// A panel asking for a file browsed already (↵ on its row) keeps its provisional tab: the
/// next file browsed gets a tab of its own.
#[test]
fn a_panel_s_open_keeps_the_tab_browsed() {
    let (mut wb, dir) = workbench(false);
    wb.open_project(&dir).unwrap();
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    assert_eq!(names(&wb), ["~a.txt"]);
    let asked = FileOpening::of(dir.join("a.txt")).at(0, None);
    let open = ui_workbench::ToolPanelAction::View(ViewerAction::Open(asked));
    wb.side_action(&mut TextSystem::new(), open);
    assert_eq!(names(&wb), ["a.txt"], "kept");
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    assert_eq!(names(&wb), ["a.txt", "~b.txt"]);
}

/// A view that says when it's let go.
#[derive(Debug)]
struct Watched(Arc<std::sync::atomic::AtomicBool>);

impl ui_workbench::Viewer for Watched {
    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
    }
}

/// The file a provisional tab showed is let go whole when the next one browsed takes its
/// place: its view (a picture, a page) and its text, as a closed tab's; browsing never fills
/// "Reopen Closed Tab".
#[test]
fn a_replaced_file_is_let_go() {
    let (mut wb, dir) = workbench(false);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let kind = ("test", ui_workbench::ViewerKind::Replace);
    let view = TabViewer::new(Box::new(Watched(Arc::clone(&gone))), kind, ViewMode::Preview);
    wb.tabs[0].viewer = Some(view);
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    assert_eq!(names(&wb), ["~b.txt"]);
    assert!(gone.load(std::sync::atomic::Ordering::Acquire), "its view let go");
    assert!(wb.data.closed.is_empty(), "not a tab closed: {:?}", wb.data.closed);
}

/// Thirty files browsed hold one file's text, not thirty (plan 117e's measure).
#[test]
fn files_browsed_hold_one_file() {
    let (mut wb, dir) = workbench(false);
    /// A file's size: a middling source file.
    const SIZE: usize = 50 * 1024;
    let line = "$value = $this->repository->find($id) ?? throw new NotFound($id);\n";
    let text = line.repeat(SIZE / line.len());
    let held = |wb: &Workbench| wb.tabs.iter().map(|t| t.doc.memory().0).sum::<usize>();
    for i in 0..30 {
        let path = dir.join(format!("f{i:02}.php"));
        std::fs::write(&path, &text).unwrap();
        ask(&mut wb, FileOpening::of(path).provisional());
    }
    assert_eq!(wb.tabs.len(), 1);
    let one = held(&wb);
    assert!(one < 2 * text.len(), "one file's text: {one} bytes");
}

/// A glance at a file not on disk (a remote project's, still to be brought) brings nothing:
/// no tab, the keys left in the list.
#[test]
fn a_glance_at_a_file_not_here_brings_nothing() {
    let (mut wb, dir) = workbench(true);
    wb.move_focus(Focus::Side(ui_workbench::Dock::Left));
    ask(&mut wb, FileOpening::of(dir.join("remote.php")).glance());
    assert!(wb.tabs.is_empty() && wb.opening_paths().next().is_none(), "nothing opened");
    assert_eq!(wb.focus.owner, Focus::Side(ui_workbench::Dock::Left), "the keys stay");
}

/// A file browsed at a place (a refactoring's place clicked), its place gone to once it's
/// read: the keys stay where the browsing goes on.
#[test]
fn a_place_browsed_leaves_the_keys() {
    let (mut wb, dir) = workbench(true);
    let list = Focus::Side(ui_workbench::Dock::Left);
    wb.move_focus(list);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).at(0, Some(1)).provisional());
    reads_end(&mut wb);
    wb.go_to_pending_place(&mut TextSystem::new());
    assert_eq!(names(&wb), ["~a.txt"]);
    assert_eq!(wb.focus.owner, list, "the keys stay");
    let cursor = wb.tabs[0].doc.selections().primary().head;
    assert_eq!(cursor, 1, "its place gone to");
}

/// A provisional tab changed then saved before the poll that keeps changed tabs: kept all
/// the same, the next file browsed beside it.
#[test]
fn a_provisional_tab_saved_is_kept() {
    let (mut wb, dir) = workbench(false);
    ask(&mut wb, FileOpening::of(dir.join("a.txt")).provisional());
    wb.type_text(&mut TextSystem::new(), "x");
    wb.save_tab(0, None).unwrap();
    ask(&mut wb, FileOpening::of(dir.join("b.txt")).provisional());
    assert_eq!(names(&wb), ["a.txt", "~b.txt"]);
}
