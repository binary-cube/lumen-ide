use std::sync::atomic::{AtomicBool, Ordering};

use kernel::PhysicalSize;
use platform_api::{Application, Key, KeyEvent, NamedKey};
use render_api::{RenderError, RenderOptions, RenderTarget, Renderer, RendererFactory};

use super::super::fake::{self, Told};
use super::*;
use crate::app::Shared;
use crate::app::tests::CountingDriver;
use crate::module_manager::tests::alone;

/// The app's windows with one project open, in system window 100 (what draws in it only
/// counts), and the folder the projects are made in.
struct Setup {
    windows: AppWindows,
    told: Arc<Told>,
    first: WindowId,
    dir: kernel::Scratch,
    /// What draws in a new window crashes, while set.
    falls: Arc<AtomicBool>,
}

/// [`CountingDriver`], crashing when told.
#[derive(Debug)]
struct Falling(Arc<AtomicBool>);

impl RendererFactory for Falling {
    fn name(&self) -> &'static str {
        CountingDriver.name()
    }

    fn create(
        &self,
        target: Arc<dyn RenderTarget>,
        size: PhysicalSize,
        options: &RenderOptions,
    ) -> Result<Box<dyn Renderer>, RenderError> {
        assert!(!self.0.load(Ordering::SeqCst), "told to crash");
        CountingDriver.create(target, size, options)
    }
}

const MAIN: WindowId = WindowId(100);

fn project(dir: &kernel::Scratch, name: &str) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("notes.txt"), "one\n").unwrap();
    path
}

fn setup() -> Setup {
    let dir = kernel::Scratch::new("project-groups");
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let themes = crate::themes::Themes::load(&support.themes);
    let syntax = Arc::clone(&support.syntax);
    let fonts =
        std::thread::spawn(|| (text_layout::TextSystem::new(), text_layout::FontFamily::Monospace));
    let mut shared = Shared::new(
        (themes, syntax, fonts),
        (render_api::RenderOptions::default(), Instant::now()),
    );
    let falls = Arc::new(AtomicBool::new(false));
    shared.drivers = vec![Box::new(Falling(Arc::clone(&falls)))];
    let support = Arc::new(support);
    let ports = crate::workbench::Ports::local();
    let first = Workbench::new(Arc::clone(&support), ports.clone());
    let sessions = crate::sessions::AppSessions::load();
    let mut windows = AppWindows::new((shared, support, ports), (first, false), sessions);
    let (window, told) = fake::window(MAIN.0);
    windows.window_opened(window);
    let first = windows.windows[0].0;
    windows.windows[0].1.open_initial_paths(&[project(&dir, "shop")]);
    windows.event(MAIN, PlatformEvent::Wake);
    Setup { windows, told, first, dir, falls }
}

impl Setup {
    /// Project `name` opened beside the first; its seat.
    fn beside(&mut self, name: &str) -> WindowId {
        let path = project(&self.dir, name);
        self.ask(GroupAsk::Open(path));
        self.windows.windows.last().unwrap().0
    }

    fn ask(&mut self, ask: GroupAsk) {
        self.windows.shared.ask_windows(SeatAsk::Group(self.first, ask));
        self.windows.event(MAIN, PlatformEvent::Wake);
    }

    fn shown(&self) -> Option<WindowId> {
        self.windows.groups.at(MAIN).map(|g| g.shown())
    }

    fn drawn_by(&self, id: WindowId) -> bool {
        self.windows.windows[self.windows.index(id).unwrap()].1.has_renderer()
    }

    /// System window `id` opened with nothing in it; its seat.
    fn blank(&mut self, id: u64) -> (WindowId, Arc<Told>) {
        let (window, told) = fake::window(id);
        self.windows.window_opened(window);
        (self.windows.windows.last().unwrap().0, told)
    }

    fn ask_from(&mut self, by: WindowId, ask: GroupAsk) {
        self.windows.shared.ask_windows(SeatAsk::Group(by, ask));
        self.windows.event(MAIN, PlatformEvent::Wake);
    }

    fn is_gone(&self, window: u64) -> bool {
        self.windows.gone.contains(&WindowId(window))
    }

    /// `notes.txt` of project `id` opened and changed, not saved.
    fn change_notes(&mut self, id: WindowId) {
        let i = self.windows.index(id).unwrap();
        let app = &mut self.windows.windows[i].1;
        let notes = app.project_root().unwrap().join("notes.txt");
        app.type_for_tests(&notes, "changed ");
        assert!(app.asks_before_closing(false), "not saved");
    }
}

fn escape() -> PlatformEvent {
    PlatformEvent::Key(KeyEvent {
        key: Key::Named(NamedKey::Escape),
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
        text: None,
        numpad: false,
        physical: None,
    })
}

/// A project opened beside another comes on screen with the window's drawing; back to the
/// first, the drawing goes with it; the one off screen is neither closed nor drawn when its
/// work wakes it.
#[test]
fn projects_take_turns_on_their_window_s_screen() {
    if !alone("windows::switching::tests::projects_take_turns_on_their_window_s_screen") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let second = s.beside("blog");
    assert_ne!(first, second);
    assert_eq!(s.windows.groups.len(), 1, "no other window");
    assert_eq!(s.shown(), Some(second));
    assert!(s.drawn_by(second) && !s.drawn_by(first));
    assert!(s.told.title.locked().contains("blog"), "its title on the window");
    let open = s.windows.shared.project_windows.borrow().clone();
    assert_eq!(open.len(), 2);
    assert!(open.iter().all(|p| p.group == MAIN.0));
    assert_eq!(open.iter().filter(|p| p.shown).count(), 1);
    // Its own work wakes the one off screen: it goes on.
    let waker = s.windows.windows[0].1.system_window().unwrap().waker();
    waker();
    assert!(matches!(s.windows.event(MAIN, PlatformEvent::Wake), Control::Continue));
    assert_eq!(s.windows.windows.len(), 2, "not closed for having nothing to draw with");
    // Brought in front, as a module's shortcut does.
    s.windows.windows[1].1.system_window().unwrap().focus_window(first);
    s.windows.event(MAIN, PlatformEvent::Wake);
    assert_eq!(s.shown(), Some(first));
    assert!(s.drawn_by(first) && !s.drawn_by(second));
    assert!(s.told.title.locked().contains("shop"));
    assert_eq!(s.told.focused.locked().last(), Some(&MAIN.0));
    // The same folder again: the one open is shown, not a second.
    let again = s.dir.path().join("blog");
    s.ask(GroupAsk::Open(again));
    assert_eq!((s.windows.windows.len(), s.shown()), (2, Some(second)));
}

/// A project moved to a window of its own keeps its app; brought back, the window it leaves
/// empty is closed.
#[test]
fn a_project_leaves_for_its_own_window_and_comes_back() {
    if !alone("windows::switching::tests::a_project_leaves_for_its_own_window_and_comes_back") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let second = s.beside("blog");
    *s.told.position.locked() = Some(Point::new(50.0, 60.0));
    s.ask(GroupAsk::Detach { window: second.0, at: Some((700, 300)) });
    assert_eq!(s.told.opened.load(Ordering::SeqCst), 1, "a window asked for");
    let (own, own_told) = fake::window(200);
    s.windows.window_opened(own);
    assert_eq!(s.windows.windows.len(), 2, "the same two apps");
    assert_eq!(s.windows.groups.len(), 2);
    assert_eq!(s.shown(), Some(first));
    assert!(s.drawn_by(first), "the first has its window's drawing");
    assert!(own_told.title.locked().contains("blog"));
    let at = own_told.position.locked().unwrap();
    assert_eq!((at.x, at.y), (750.0 - HELD_BY, 360.0 - HELD_BY), "where it was let go");
    // Back beside the first one.
    s.ask(GroupAsk::Host { window: second.0, beside: first.0 });
    assert_eq!(s.windows.groups.len(), 1);
    assert_eq!(s.shown(), Some(second));
    assert!(matches!(s.windows.event(WindowId(200), PlatformEvent::Wake), Control::Close));
    assert_eq!(s.windows.windows.len(), 2);
}

/// The projects sharing a window are kept so in the session, and come back beside the first
/// of them, the one shown on screen; without who offers it, each goes to its own window.
#[test]
fn a_session_brings_a_shared_window_back_together() {
    if !alone("windows::switching::tests::a_session_brings_a_shared_window_back_together") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    assert_eq!(s.windows.session_windows()[0].group, None, "alone in its window");
    let second = s.beside("blog");
    let kept = s.windows.session_windows();
    assert_eq!(kept.iter().map(|w| w.group).collect::<Vec<_>>(), [Some(0), Some(0)]);
    assert_eq!(kept.iter().map(|w| w.shown).collect::<Vec<_>>(), [false, true]);
    s.ask(GroupAsk::Close { window: second.0 });
    let paths: Vec<PathBuf> = kept[1].project.iter().cloned().collect();
    assert!(s.windows.regroup(&kept[1], &paths).is_none(), "the first isn't back yet");
    s.windows.reopen_groups = super::super::reopening::Regrouping::back(0, first);
    let again = s.windows.regroup(&kept[1], &paths).unwrap();
    assert_eq!(s.windows.groups.len(), 1);
    assert_eq!(s.shown(), Some(again));
    s.windows.part_groups();
    assert_eq!(s.told.opened.load(Ordering::SeqCst), 0, "offered: they stay together");
    let mut without = crate::modules::load(&extensions::ModuleSelection::default()).0;
    without.loaded = Arc::default();
    s.windows.support = Arc::new(without);
    s.windows.part_groups();
    assert_eq!(s.told.opened.load(Ordering::SeqCst), 1, "the one off screen asks for its own");
    s.windows.window_opened(fake::window(200).0);
    assert_eq!((s.windows.groups.len(), s.windows.windows.len()), (2, 2));
}

/// One project closed: the window shows the next one and stays.
#[test]
fn closing_one_project_leaves_the_others_in_the_window() {
    if !alone("windows::switching::tests::closing_one_project_leaves_the_others_in_the_window") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let second = s.beside("blog");
    s.ask(GroupAsk::Close { window: second.0 });
    assert_eq!(s.windows.windows.len(), 1);
    assert_eq!(s.shown(), Some(first));
    assert!(s.drawn_by(first));
    assert_eq!(s.windows.shared.windows.get(), 1);
}

/// The window closed with everything in it: a project with a file not saved is shown and
/// asks; told no, every project stays as it was; asked nothing, all go with the window.
#[test]
fn the_window_closes_with_all_its_projects_or_with_none() {
    if !alone("windows::switching::tests::the_window_closes_with_all_its_projects_or_with_none") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let second = s.beside("blog");
    s.change_notes(first);
    let asked = s.windows.event(MAIN, PlatformEvent::CloseRequested);
    assert!(matches!(asked, Control::Continue), "it asks first");
    assert_eq!(s.shown(), Some(first), "the one asking on screen");
    assert_eq!(s.windows.windows.len(), 2);
    s.windows.event(MAIN, escape());
    assert_eq!(s.windows.windows.len(), 2, "told no: nothing closes");
    assert!(s.windows.groups.at(MAIN).unwrap().closing.is_none());
    assert_eq!(s.windows.shared.windows.get(), 2);
    // Two with something to ask: the first let go of its file, the second told no — the
    // first has it back.
    s.change_notes(second);
    s.windows.event(MAIN, PlatformEvent::CloseRequested);
    assert_eq!(s.shown(), Some(first));
    let i = s.windows.index(first).unwrap();
    s.windows.windows[i].1.answer_for_tests("discard");
    s.windows.event(MAIN, PlatformEvent::Wake);
    assert_eq!(s.shown(), Some(second), "then the second asks");
    assert_eq!(s.windows.windows[i].1.tabs_for_tests(), 0);
    s.windows.event(MAIN, escape());
    assert_eq!(s.windows.windows.len(), 2);
    assert_eq!(s.windows.windows[i].1.tabs_for_tests(), 1, "its file open again");
    let j = s.windows.index(second).unwrap();
    s.windows.windows[j].1.save_for_tests();
    // Nothing left to ask: all close at once.
    let closed = s.windows.event(MAIN, PlatformEvent::CloseRequested);
    assert!(matches!(closed, Control::Close));
    assert!(s.windows.windows.is_empty() && s.windows.index(second).is_none());
}

/// Files open alone would have no square to come back by: a project asked beside them opens
/// in a window of its own, and none is brought there.
#[test]
fn files_open_alone_share_their_window_with_no_project() {
    if !alone("windows::switching::tests::files_open_alone_share_their_window_with_no_project") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let (loose, told) = s.blank(200);
    let note = s.dir.path().join("note.md");
    std::fs::write(&note, "x").unwrap();
    let i = s.windows.index(loose).unwrap();
    s.windows.windows[i].1.type_for_tests(&note, "changed ");
    let blog = project(&s.dir, "blog");
    s.ask_from(loose, GroupAsk::Open(blog));
    assert_eq!(told.opened.load(Ordering::SeqCst), 1, "a window asked for it");
    s.ask_from(loose, GroupAsk::Host { window: first.0, beside: loose.0 });
    assert!(s.windows.groups.iter().all(|g| g.len() == 1));
    assert!(s.windows.groups.is_shown(loose));
}

/// A project brought to a blank window takes its place: nothing blank is left behind it.
#[test]
fn a_project_takes_a_blank_window_s_place() {
    if !alone("windows::switching::tests::a_project_takes_a_blank_window_s_place") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let (blank, _) = s.blank(200);
    let shop = s.dir.path().join("shop");
    s.ask_from(blank, GroupAsk::Open(shop));
    assert!(s.windows.index(blank).is_none(), "the blank one gone");
    let group = s.windows.groups.at(WindowId(200)).unwrap();
    assert_eq!(group.seats().collect::<Vec<_>>(), [first]);
    assert!(s.is_gone(MAIN.0), "the window it left closes");
}

/// A square let go over a window's strip joins it only where that strip is seen: under the
/// window it's dragged from, the project gets a window of its own.
#[test]
fn a_project_joins_only_a_strip_that_is_seen() {
    if !alone("windows::switching::tests::a_project_joins_only_a_strip_that_is_seen") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let second = s.beside("blog");
    let (other, told) = s.blank(200);
    let docs = project(&s.dir, "docs");
    let i = s.windows.index(other).unwrap();
    s.windows.windows[i].1.open_initial_paths(&[docs]);
    *s.told.position.locked() = Some(Point::new(0.0, 0.0));
    // Its strip under the first window's editor.
    *told.position.locked() = Some(Point::new(600.0, 100.0));
    s.ask(GroupAsk::Detach { window: second.0, at: Some((620, 300)) });
    assert_eq!(s.told.opened.load(Ordering::SeqCst), 1, "a window of its own");
    assert_eq!(s.windows.groups.of(other).unwrap().len(), 1);
    // Beside it, seen.
    *told.position.locked() = Some(Point::new(1100.0, 100.0));
    s.ask(GroupAsk::Detach { window: second.0, at: Some((1120, 300)) });
    let joined: Vec<WindowId> = s.windows.groups.of(other).unwrap().seats().collect();
    assert_eq!(joined, [other, second]);
    assert_eq!(s.shown(), Some(first));
}

/// The app started again with nothing to open: its window in front as it is, the project
/// on screen kept.
#[test]
fn another_start_keeps_the_project_on_screen() {
    if !alone("windows::switching::tests::another_start_keeps_the_project_on_screen") {
        return;
    }
    let mut s = setup();
    let second = s.beside("blog");
    s.told.focused.locked().clear();
    s.windows.open_start(Vec::new());
    s.windows.event(MAIN, PlatformEvent::Wake);
    assert_eq!(s.shown(), Some(second));
    assert_eq!(s.told.focused.locked().last(), Some(&MAIN.0), "in front");
}

/// A project that can't be kept after falling as it comes on screen takes its window along.
#[test]
fn a_window_emptied_by_a_fall_is_closed() {
    if !alone("windows::switching::tests::a_window_emptied_by_a_fall_is_closed") {
        return;
    }
    let mut s = setup();
    let second = s.beside("blog");
    s.ask(GroupAsk::Detach { window: second.0, at: None });
    // Fallen just before: not made again.
    s.windows.fallen.push((second, kernel::time::now()));
    s.falls.store(true, Ordering::SeqCst);
    s.windows.window_opened(fake::window(200).0);
    assert!(s.windows.index(second).is_none());
    assert!(matches!(s.windows.event(WindowId(200), PlatformEvent::Wake), Control::Close));
    assert_eq!(s.windows.windows.len(), 1, "the other one stays");
}

/// A window opened for a project while the modules load again: put where it was asked, the
/// one it empties closed; one whose project closed meanwhile closed itself.
#[test]
fn a_project_moved_during_a_reload_leaves_no_dead_window() {
    if !alone("windows::switching::tests::a_project_moved_during_a_reload_leaves_no_dead_window") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let place = WindowPlace { size: PhysicalSize::new(1000, 700), at: Some(Point::new(7.0, 9.0)) };
    let opening = |id| Opening::Seat(id, place);
    s.windows.shared.pending.borrow_mut().push_back(opening(WindowId(999)));
    s.windows.join_reload(fake::window(200).0);
    assert!(s.is_gone(200), "its project closed meanwhile");
    s.windows.shared.pending.borrow_mut().push_back(opening(first));
    let (window, told) = fake::window(300);
    s.windows.join_reload(window);
    assert!(s.is_gone(MAIN.0), "left empty");
    assert_eq!(*told.position.locked(), place.at);
    assert_eq!(s.windows.groups.of(first).map(|g| g.window.id()), Some(WindowId(300)));
}

/// A project that couldn't start again goes; the event reaches the one beside it all the same.
#[test]
fn a_project_gone_leaves_the_event_to_the_others() {
    if !alone("windows::switching::tests::a_project_gone_leaves_the_event_to_the_others") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let second = s.beside("blog");
    s.windows.windows.retain(|(id, _)| *id != second);
    s.windows.orphaned.push(second);
    let docs = project(&s.dir, "docs");
    s.ask(GroupAsk::Open(docs));
    let left: Vec<WindowId> = s.windows.groups.of(first).unwrap().seats().collect();
    assert!(!left.contains(&second));
    assert_eq!(left.len(), 2, "what was asked is done in the same event");
}

/// The last project of a closing window waits for the app's programs to end: it's on screen
/// while it does, whichever was before.
#[cfg(target_os = "macos")]
#[test]
fn what_a_closing_window_waits_for_is_on_screen() {
    if !alone("windows::switching::tests::what_a_closing_window_waits_for_is_on_screen") {
        return;
    }
    let mut s = setup();
    let first = s.first;
    let second = s.beside("blog");
    s.windows.show_seat(first);
    let mut program = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    let closed = s.windows.event(MAIN, PlatformEvent::CloseRequested);
    let shown = s.shown();
    let _ = program.kill();
    let _ = program.wait();
    assert!(matches!(closed, Control::Continue), "it waits");
    assert_eq!(shown, Some(second), "the one waiting");
}
