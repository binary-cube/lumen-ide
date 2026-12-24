//! Files shown by the modules' viewers: who's asked first (the binary files' notice last),
//! a data file opened as data, a CSV's data shown first with its text kept as a text
//! file's (saved, reloaded).

use super::*;
use kernel::sync::Locked;

fn workbench() -> Workbench {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb
}

fn scratch(name: &str) -> (PathBuf, kernel::Scratch) {
    let held = kernel::Scratch::new(&format!("viewers-{name}"));
    let dir = held.to_path_buf();
    (crate::workbench::canonical(&dir), held)
}

#[test]
fn the_binary_files_notice_is_asked_last() {
    let wb = workbench();
    let ids: Vec<&str> = wb.support.viewers.iter().map(|v| v.id()).collect();
    assert_eq!(ids.last(), Some(&"binary"), "{ids:?}");
    assert!(ids.contains(&"data"));
}

#[test]
fn a_sqlite_file_opens_as_data_and_other_bytes_as_binary() {
    let (dir, _dir_held) = scratch("sqlite");
    let db = dir.join("shop.db");
    let mut bytes = b"SQLite format 3\0".to_vec();
    bytes.extend([0u8; 84]);
    std::fs::write(&db, &bytes).unwrap();
    let blob = dir.join("other.db");
    std::fs::write(&blob, [0u8, 1, 2, 3, 0, 9]).unwrap();
    let mut wb = workbench();
    wb.open_file(&db).unwrap();
    let v = wb.tabs[wb.active].viewer.as_ref().unwrap();
    assert_eq!((v.provider, v.kind), ("data", ui_workbench::ViewerKind::Replace));
    wb.open_file(&blob).unwrap();
    let v = wb.tabs[wb.active].viewer.as_ref().unwrap();
    assert_eq!(v.provider, "binary", "not a database: the notice");
    kernel::scratch::remove_all(&dir);
}

/// A `.drawio` file opens in our diagram editor while it's shown, and in draw.io's tab while
/// it's hidden (the default: docs/plan/82) — the file's own tab either way.
#[test]
fn a_diagram_opens_in_our_editor_or_in_draw_io_while_ours_is_hidden() {
    let (dir, _dir_held) = scratch("drawio");
    let file = dir.join("flow.drawio");
    std::fs::write(&file, "<mxfile><diagram id=\"a\" name=\"Page-1\"></diagram></mxfile>").unwrap();
    for (hidden, opener) in [(false, "drawio"), (true, "diagram-web")] {
        let selection = extensions::ModuleSelection {
            hidden: if hidden { vec!["tool.diagram-editor".into()] } else { Vec::new() },
            ..Default::default()
        };
        let (support, _) = crate::modules::load(&selection);
        let mut wb = Workbench::new(Arc::new(support), Ports::local());
        wb.forget_projects();
        wb.resize(PhysicalSize::new(1200, 800), 1.0);
        wb.open_file(&file).unwrap();
        let tab = &wb.tabs[wb.active];
        let v = tab.viewer.as_ref().unwrap();
        assert_eq!((v.provider, v.kind), (opener, ui_workbench::ViewerKind::Replace));
        assert_eq!(tab.doc.path(), Some(file.as_path()), "the file's own tab");
    }
    kernel::scratch::remove_all(&dir);
}

#[test]
fn a_csv_shows_its_data_first_and_its_text_stays_a_text_files() {
    let (dir, _dir_held) = scratch("csv");
    let csv = dir.join("people.csv");
    std::fs::write(&csv, "id,name\n1,Ana\n").unwrap();
    let mut wb = workbench();
    wb.open_file(&csv).unwrap();
    let tab = &wb.tabs[wb.active];
    let v = tab.viewer.as_ref().unwrap();
    assert_eq!((v.provider, v.kind), ("data", ui_workbench::ViewerKind::Preview));
    assert_eq!(v.mode, ViewMode::Preview, "the data first");
    assert!(tab.holds_text());
    assert_eq!(tab.doc.buffer().to_string(), "id,name\n1,Ana\n", "the text is there, as it was");
    // Edited (from the editor, a toggle away), it's saved as any text file.
    wb.set_file_text(&csv, "id,name\n1,Ana\n2,Dan\n");
    wb.edit_moments.last = Some(std::time::Instant::now() - crate::autosave::IDLE);
    assert!(wb.autosave(false));
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), "id,name\n1,Ana\n2,Dan\n");
    // Written by another program (a commit of its data): the clean text follows.
    std::fs::write(&csv, "id,name\n1,Ana\n2,Dan\n3,Ion\n").unwrap();
    assert!(wb.reload_written(std::slice::from_ref(&csv)));
    assert_eq!(wb.tabs[wb.active].doc.buffer().to_string(), "id,name\n1,Ana\n2,Dan\n3,Ion\n");
    kernel::scratch::remove_all(&dir);
}

#[test]
fn a_views_own_menu_rows_come_back_to_it() {
    let entries = vec![
        ui_workbench::ViewMenuEntry::item("grid:copy:tsv", "Copy"),
        ui_workbench::ViewMenuEntry::Separator,
        ui_workbench::ViewMenuEntry::Submenu {
            label: "As".into(),
            icon: None,
            entries: vec![ui_workbench::ViewMenuEntry::item("grid:copy:json", "JSON")],
        },
    ];
    let menu = view_menu(entries);
    let ids: Vec<String> = menu
        .iter()
        .flat_map(|e| match e {
            ui_workbench::MenuEntry::Item { id, .. } => vec![id.clone()],
            ui_workbench::MenuEntry::Submenu { entries, .. } => entries
                .iter()
                .filter_map(|e| match e {
                    ui_workbench::MenuEntry::Item { id, .. } => Some(id.clone()),
                    _ => None,
                })
                .collect(),
            ui_workbench::MenuEntry::Separator => Vec::new(),
        })
        .collect();
    assert_eq!(ids, ["view-menu:grid:copy:tsv", "view-menu:grid:copy:json"]);
}

/// The middle of a rectangle.
fn middle(r: Rect) -> Point {
    Point::new(r.min_x() + r.size.width / 2.0, r.min_y() + r.size.height / 2.0)
}

#[test]
fn in_split_the_half_clicked_has_the_keys() {
    let (dir, _dir_held) = scratch("split-keys");
    let csv = dir.join("people.csv");
    std::fs::write(&csv, "id,name\n1,Ana\n").unwrap();
    let mut text = TextSystem::new();
    let mut wb = workbench();
    wb.open_file(&csv).unwrap();
    wb.set_viewer_mode_split();
    let (viewer, editor) = {
        let tab = &wb.tabs[wb.active];
        (tab.viewer.as_ref().unwrap().bounds, tab.view.bounds())
    };
    // The text's half has them first: typing edits it, its commands are the editor's.
    let before = wb.tabs[wb.active].doc.version();
    wb.mouse_down(&mut text, (middle(editor), 1), (false, false, false));
    assert!(wb.editor_focused());
    wb.type_text(&mut text, "x");
    assert_ne!(wb.tabs[wb.active].doc.version(), before, "typed in the text");
    assert_eq!(wb.key_place(), Some(command_model::When::Editor));
    // A click in the grid's half: its keys (the view's commands, nothing typed in the text).
    wb.mouse_down(&mut text, (middle(viewer), 1), (false, false, false));
    assert!(!wb.editor_focused());
    assert_eq!(wb.key_place(), Some(command_model::When::View("data")));
    let version = wb.tabs[wb.active].doc.version();
    wb.type_text(&mut text, "y");
    wb.edit_key(&mut text, EditKey::Enter { shift: false });
    wb.edit_key(&mut text, EditKey::Backspace { word: false });
    assert_eq!(wb.tabs[wb.active].doc.version(), version, "the text untouched");
    assert!(!wb.select_all(&mut text) || wb.tabs[wb.active].doc.selections().primary().is_empty());
    // Back in the text: its keys again.
    wb.mouse_down(&mut text, (middle(editor), 1), (false, false, false));
    assert!(wb.editor_focused());
    wb.type_text(&mut text, "z");
    assert_ne!(wb.tabs[wb.active].doc.version(), version);
    kernel::scratch::remove_all(&dir);
}

#[test]
fn a_preview_without_keys_leaves_them_to_the_text() {
    let (dir, _dir_held) = scratch("split-markdown");
    let md = dir.join("notes.md");
    std::fs::write(&md, "# Notes\n").unwrap();
    let mut text = TextSystem::new();
    let mut wb = workbench();
    wb.open_file(&md).unwrap();
    wb.set_viewer_mode_split();
    let Some(viewer) = wb.tabs[wb.active].viewer.as_ref().map(|v| v.bounds) else {
        // No preview for Markdown in this build: nothing to check.
        return;
    };
    wb.mouse_down(&mut text, (middle(viewer), 1), (false, false, false));
    let version = wb.tabs[wb.active].doc.version();
    wb.type_text(&mut text, "x");
    assert_ne!(wb.tabs[wb.active].doc.version(), version, "typed in the text, as before");
    assert_eq!(wb.key_place(), Some(command_model::When::Editor));
    kernel::scratch::remove_all(&dir);
}

/// A project in a scratch folder (`a.txt`), opened.
fn with_project(name: &str) -> (Workbench, PathBuf) {
    let (dir, held) = scratch(name);
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    let mut wb = workbench();
    wb.keep(held);
    wb.open_project(&dir).unwrap();
    paint(&mut wb);
    (wb, dir)
}

fn paint(wb: &mut Workbench) {
    wb.paint(&mut TextSystem::new(), &mut render_api::Scene::default());
}

fn source(wb: &Workbench) -> Arc<dyn workbench_model::ResourceSource> {
    Arc::clone(&wb.task.data) as Arc<dyn workbench_model::ResourceSource>
}

/// Who holds the window's picture besides the window (a shown view's hub).
fn held(wb: &Workbench) -> usize {
    Arc::strong_count(&wb.task.data) - 1
}

fn wait(done: impl FnMut() -> bool) -> bool {
    kernel::eventually::until(std::time::Duration::from_secs(20), done)
}

/// A click, the command it asks for run (as the app's loop does).
fn click(wb: &mut Workbench, text: &mut TextSystem, p: Point) {
    if let MouseResult::Command(id) = wb.mouse_down(text, (p, 1), (false, false, false)) {
        wb.run_command_named(id);
    }
}

/// The parts are listed in their kinds: the index under Indexing, the terminal under
/// Terminals, git and the formatters under External programs — those with nothing running
/// (no session, no program) not listed at all.
#[test]
fn the_parts_come_in_their_groups() {
    use workbench_model::ResourceSource;
    use workbench_model::resources::{APP, INDEXING, MODULES, PROGRAMS, TERMINALS};
    let (wb, dir) = with_project("tasks-groups");
    // The app's own (filled in only while watched) and the modules' reporters'.
    let mut parts = wb.app_parts();
    parts.extend(wb.task.data.snapshot().parts);
    // (Each module also has its own row, among the modules, named as the module.)
    let group = |owner: &str, name: &str| {
        let part = |p: &&workbench_model::ResourceUse| p.owner == owner && p.name == name;
        let found: Vec<_> = parts.iter().filter(part).map(|p| p.group).collect();
        found.iter().copied().find(|g| *g != MODULES).or(found.first().copied())
    };
    assert_eq!(group("app", &i18n::t("tasks.index")), Some(INDEXING));
    assert_eq!(group("app", &i18n::t("tasks.ui")), Some(APP));
    // Not the module's own row (named as the module): its part, if it has one now.
    let part_group = |owner: &str, name: &str| group(owner, name).filter(|g| *g != MODULES);
    assert!(matches!(part_group("terminal", &i18n::t("tasks.terminal")), None | Some(TERMINALS)));
    // Git's: listed once it follows a project (it loads when first needed).
    assert!(matches!(part_group("vcs.git", &i18n::t("tasks.git_programs")), None | Some(PROGRAMS)));
    assert!(matches!(part_group("vcs.git", &i18n::t("tasks.git")), None | Some(PROGRAMS)));
    assert!(matches!(part_group("quality", &i18n::t("tasks.quality")), None | Some(PROGRAMS)));
    kernel::scratch::remove_all(&dir);
}

/// Where the MCP server listens, while it does.
/// A secret store in memory (never the keychain).
#[derive(Default)]
struct MemorySecret(std::sync::Mutex<Option<String>>);

impl kernel::SecretStore for MemorySecret {
    fn get(&self, _: &str) -> Option<kernel::Secret> {
        self.0.lock().unwrap().as_deref().map(kernel::Secret::new)
    }
    fn set(&self, _: &str, secret: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(secret.to_owned());
        Ok(())
    }
    fn remove(&self, _: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// A session's terminal tab renamed by the user (Rename Tab…, the file's dialog): its tab's
/// name changes, and its session is asked to be renamed too (whoever follows it).
#[test]
fn a_session_s_tab_is_renamed_from_its_dialog() {
    use contracts::terminal::{RunInTerminal, TerminalPlace};
    let (mut wb, dir) = with_project("tab-rename");
    let host: &mut dyn workbench_model::WorkbenchHost = &mut wb;
    let run = RunInTerminal {
        launch: agents::Launch::new("/bin/cat", &[], None),
        key: "fake-session-1".into(),
        title: "Claude Code".into(),
        icon: None,
        place: TerminalPlace::Editor,
    };
    assert_eq!(host.ask(run), Some(true));
    let i = wb.active;
    assert!(wb.tab_renamable(i));
    wb.ask_view_rename(i);
    // Typed in the dialog's field (with what a paste may bring).
    wb.over_editor.dialogs.dialog.input.as_mut().unwrap().set_text("  test-new-tab\n");
    assert!(wb.answer_dialog(Some("rename")));
    assert_eq!(wb.tabs[wb.active].title(), "test-new-tab");
    // Its session asked to be renamed too (as the view's own action).
    let asked = wb.tabs[wb.active].viewer.as_mut().unwrap().viewer.take_action();
    assert!(format!("{asked:?}").contains("RenameSession"), "{asked:?}");
    kernel::scratch::remove_all(&dir);
}

/// A large Markdown file opened (its preview laid out on a worker): once shown, nothing
/// keeps loading — the app would draw it 20 times a second for nothing.
#[test]
fn a_shown_markdown_file_stops_loading() {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 2.0);
    wb.set_waker(Arc::new(|| {}));
    let dir = std::env::temp_dir().join(format!("md-loading-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("README.md");
    let source: String = (0..1500)
        .map(|i| {
            format!(
                "## Section {i}\n\nSome **bold** text and `code` with a [link](https://example.com) in paragraph {i}.\n\n- item one\n- item two\n\n"
            )
        })
        .collect();
    std::fs::write(&file, source).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    let mut why = String::new();
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(15))
        .every(std::time::Duration::from_millis(20))
        .until(|| {
            wb.paint(&mut text, &mut Scene::default());
            wb.poll_viewers();
            if !wb.loading() {
                return true;
            }
            why = format!("loaders {:?}", wb.painted.wish.loaders().collect::<Vec<_>>());
            false
        });
    let loading = wb.loading();
    kernel::scratch::remove_all(&dir);
    assert!(!loading, "still loading: {why}");
}

/// A view with an app page: what it was told, what it has to send.
struct AppView {
    page: u128,
    told: Arc<std::sync::Mutex<Vec<ui_workbench::WebEvent>>>,
    sends: Vec<(u128, String)>,
}

impl ui_workbench::Viewer for AppView {
    fn web(&self) -> Option<&dyn ui_workbench::WebView> {
        Some(self)
    }

    fn web_mut(&mut self) -> Option<&mut dyn ui_workbench::WebView> {
        Some(self)
    }

    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}
}

impl ui_workbench::WebView for AppView {
    fn web_page(&self) -> Option<ui_workbench::WebPage> {
        Some(ui_workbench::WebPage {
            id: self.page,
            source: ui_workbench::WebSource::App {
                root: Arc::from(Path::new("/apps/one")),
                entry: "index.html".into(),
            },
            area: Rect::new((0.0, 0.0), (10.0, 10.0)),
            freeze: false,
            engine: ui_workbench::WebEngine::Any,
        })
    }

    fn web_event(&mut self, page: u128, event: ui_workbench::WebEvent) {
        assert_eq!(page, self.page);
        self.told.lock().unwrap().push(event);
    }

    fn take_web_sends(&mut self) -> Vec<(u128, String)> {
        std::mem::take(&mut self.sends)
    }
}

#[test]
fn an_app_pages_messages_reach_the_view_that_has_it() {
    let mut wb = workbench();
    let (one, two): (Arc<std::sync::Mutex<_>>, Arc<std::sync::Mutex<_>>) =
        (Arc::default(), Arc::default());
    for (page, told) in [(1, &one), (2, &two)] {
        let view =
            AppView { page, told: Arc::clone(told), sends: vec![(page, format!("to {page}"))] };
        let mut doc = Document::new("");
        doc.mark_saved(PathBuf::from(format!("/virtual/app-{page}")));
        let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
        tab.viewer = Some(TabViewer::new(
            Box::new(view),
            ("test", ui_workbench::ViewerKind::Replace),
            ViewMode::Preview,
        ));
        wb.push_tab(tab);
    }
    let message = ui_workbench::WebEvent::Message("hello".into());
    assert!(wb.web_event(2, message.clone()));
    assert!(wb.web_event(1, ui_workbench::WebEvent::OpenLink("https://example.com/".into())));
    assert!(!wb.web_event(9, message.clone()), "no view has it: let go");
    assert_eq!(*two.lock().unwrap(), [message]);
    assert_eq!(
        *one.lock().unwrap(),
        [ui_workbench::WebEvent::OpenLink("https://example.com/".into())]
    );
    let mut sends = wb.take_web_sends();
    sends.sort();
    assert_eq!(sends, [(1, "to 1".to_owned()), (2, "to 2".to_owned())]);
    assert!(wb.take_web_sends().is_empty(), "taken once");
}

/// A page's picture is drawn only while its view is seen: the pictures are from the last
/// frame's sync, so a tab just left never flashes its page over the one shown now.
#[test]
fn a_page_left_isnt_drawn_over_the_tab_shown() {
    let mut wb = workbench();
    for page in [1, 2] {
        let view = AppView { page, told: Arc::default(), sends: Vec::new() };
        let mut doc = Document::new("");
        doc.mark_saved(PathBuf::from(format!("/virtual/app-{page}")));
        let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
        tab.viewer = Some(TabViewer::new(
            Box::new(view),
            ("test", ui_workbench::ViewerKind::Replace),
            ViewMode::Preview,
        ));
        wb.push_tab(tab);
    }
    let seen = |wb: &mut Workbench, first: bool| {
        for (i, tab) in wb.tabs.iter_mut().enumerate() {
            if let Some(v) = tab.viewer.as_mut() {
                v.shown = (i == 0) == first;
            }
        }
    };
    let picture = render_api::ImageData::live();
    let images = |wb: &Workbench| {
        let mut scene = Scene::default();
        wb.paint_page_pictures(&mut scene);
        scene.layers().iter().map(|l| l.images.len()).sum::<usize>()
    };
    wb.set_page_pictures(&[(1, picture)], &[]);
    seen(&mut wb, true);
    assert_eq!(images(&wb), 1, "its tab seen: drawn");
    seen(&mut wb, false);
    assert_eq!(images(&wb), 0, "its tab left: not drawn over the other");
}

/// A window that stays (pinned) over a page's lower half: the page ends above it, never
/// hidden; one over its upper half, or beside it, changes nothing.
#[test]
fn a_page_ends_above_a_pinned_window() {
    let page = kernel::Rect::new((0.0, 100.0), (1000.0, 800.0));
    let low = kernel::Rect::new((700.0, 700.0), (280.0, 180.0));
    let shorter = above(page, low, 10.0);
    assert_eq!((shorter.min_y(), shorter.max_y()), (100.0, 690.0));
    assert_eq!(shorter.size.width, page.size.width);
    let high = kernel::Rect::new((700.0, 150.0), (280.0, 180.0));
    assert_eq!(above(page, high, 10.0), page);
    let beside = kernel::Rect::new((1100.0, 700.0), (100.0, 100.0));
    assert_eq!(above(page, beside, 10.0), page);
}

/// A page's picture is drawn only at its page's size: never stretched or squeezed.
#[test]
fn a_page_picture_is_drawn_only_at_its_size() {
    let picture = render_api::ImageData::new(100, 50, vec![0; 100 * 50 * 4]);
    assert!(fits(&picture, kernel::Rect::new((10.0, 10.0), (100.0, 50.0))));
    assert!(fits(&picture, kernel::Rect::new((10.0, 10.0), (101.0, 49.0))), "rounding");
    assert!(!fits(&picture, kernel::Rect::new((10.0, 10.0), (160.0, 50.0))));
    assert!(!fits(&picture, kernel::Rect::new((10.0, 10.0), (100.0, 30.0))));
}

/// A page reaching its card's corners has them rounded as the card's (less the border it
/// sits inside); a page away from them stays square.
#[test]
fn a_page_s_corners_follow_its_card_s() {
    let wb = workbench();
    let card = wb.card;
    let radius = (CARD_RADIUS * wb.scale).round();
    // The card's lower part, inside its border: its bottom corners.
    let line = wb.scale.round().max(1.0);
    let area = Rect::new(
        (card.min_x() + line, card.min_y() + card.size.height / 2.0),
        (card.size.width - 2.0 * line, card.size.height / 2.0 - line),
    );
    let render_api::ImageCorners { radius: r, which: corners } = wb.page_corners(area);
    assert_eq!(corners, platform_api::Corners::BOTTOM_LEFT | platform_api::Corners::BOTTOM_RIGHT);
    assert!((r - (radius - line)).abs() < 0.01, "{r}");
    // In its middle: square.
    let inside = Rect::new((card.min_x() + 50.0, card.min_y() + 50.0), (100.0, 100.0));
    assert_eq!(wb.page_corners(inside), render_api::ImageCorners::NONE);
}

/// A view that asks for a menu under its button when pressed (and on its "more" command),
/// keeping the rows it's sent.
struct Asking {
    asked: Option<(Rect, Vec<ui_workbench::ViewMenuEntry>)>,
    chosen: Arc<std::sync::Mutex<Vec<String>>>,
    /// The presses it was told were let go.
    released: Arc<std::sync::atomic::AtomicUsize>,
}

/// The button an [`Asking`] view asks its menu under (its "Export ▾").
fn asking_button(at: Point) -> Rect {
    Rect::new((at.x - 10.0, at.y - 10.0), (40.0, 20.0))
}

impl ui_workbench::Viewer for Asking {
    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}
    fn click(&mut self, p: Point) -> Option<ui_workbench::ViewerAction> {
        let rows = vec![ui_workbench::ViewMenuEntry::item("export", "Export")];
        self.asked = Some((asking_button(p), rows));
        None
    }
    fn take_menu(&mut self) -> Option<(Rect, Vec<ui_workbench::ViewMenuEntry>)> {
        self.asked.take()
    }
    fn release(&mut self) -> bool {
        self.released.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        false
    }
    fn command(&mut self, id: &str) -> bool {
        if id == "more" {
            let rows = vec![ui_workbench::ViewMenuEntry::item("export", "Export")];
            self.asked = Some((asking_button(Point::new(100.0, 100.0)), rows));
        } else {
            self.chosen.lock().unwrap().push(id.to_owned());
        }
        true
    }
}

/// A view's menu asked for under its own button: a press opens the app's menu under that
/// button (nothing else done), its row chosen goes back to the view; a command asking for
/// it opens it too.
#[test]
fn a_view_s_asked_menu_opens_under_its_button() {
    let mut wb = workbench();
    let chosen = Arc::default();
    let released = Arc::default();
    let view = Asking { asked: None, chosen: Arc::clone(&chosen), released: Arc::clone(&released) };
    let mut doc = Document::new("");
    doc.mark_saved(PathBuf::from("/virtual/asking"));
    let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
    tab.viewer = Some(TabViewer::new(
        Box::new(view),
        ("test", ui_workbench::ViewerKind::Replace),
        ViewMode::Preview,
    ));
    wb.push_tab(tab);
    paint(&mut wb);
    let bounds = wb.tabs[wb.active].viewer.as_ref().unwrap().bounds;
    let mut text = TextSystem::new();
    let at = middle(bounds);
    assert!(matches!(
        wb.mouse_down(&mut text, (at, 1), (false, false, false)),
        MouseResult::Redraw
    ));
    assert!(wb.menus.context.is_open(), "the app's menu");
    // The press is let go: the view hears it (a part it held lets the pointer go).
    wb.mouse_up(&mut text);
    assert_eq!(released.load(std::sync::atomic::Ordering::SeqCst), 1, "its release");
    assert!(!wb.editor_input.viewer_drag, "nothing held after");
    // Its row is under the button, at its left edge.
    paint(&mut wb);
    let top = menu_under(asking_button(at), wb.scale);
    let row =
        (1..80).map(|dy| Point::new(top.x + 12.0, top.y + dy as f32)).find_map(|p| {
            match wb.menus.context.hit(p) {
                Some(ui_workbench::ContextAction::Run(id)) => Some(id),
                _ => None,
            }
        });
    assert_eq!(row.as_deref(), Some("view-menu:export"), "a row just under the button");
    wb.menus.context.close();
    assert!(wb.run_view_menu(&mut text, "export"));
    assert_eq!(*chosen.lock().unwrap(), ["export"]);
    // Asked for by a command (its keys, the palette).
    assert!(workbench_model::WorkbenchHost::view_command(&mut wb, "more"));
    assert!(wb.menus.context.is_open(), "opened after the command");
}

/// A view told the window's focus: at its first frame, then each time it changes (never
/// again while it stays).
struct FocusTold(Arc<std::sync::Mutex<Vec<bool>>>);

impl ui_workbench::Viewer for FocusTold {
    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}

    fn placed(&self) -> Option<&dyn ui_workbench::Placed> {
        Some(self)
    }

    fn placed_mut(&mut self) -> Option<&mut dyn ui_workbench::Placed> {
        Some(self)
    }
}

impl ui_workbench::Placed for FocusTold {
    fn set_window_focused(&mut self, focused: bool) {
        self.0.lock().unwrap().push(focused);
    }
}

#[test]
fn a_view_is_told_the_window_s_focus_when_it_changes() {
    let mut wb = workbench();
    let told: Arc<std::sync::Mutex<Vec<bool>>> = Arc::default();
    let mut doc = Document::new("");
    doc.mark_saved(PathBuf::from("/virtual/focus"));
    let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
    tab.viewer = Some(TabViewer::new(
        Box::new(FocusTold(Arc::clone(&told))),
        ("test", ui_workbench::ViewerKind::Replace),
        ViewMode::Preview,
    ));
    wb.push_tab(tab);
    let mut text = TextSystem::new();
    wb.set_decorations_window(true, true, false);
    wb.paint(&mut text, &mut Scene::default());
    wb.paint(&mut text, &mut Scene::default());
    wb.set_decorations_window(false, true, false);
    wb.paint(&mut text, &mut Scene::default());
    wb.set_decorations_window(true, true, false);
    wb.paint(&mut text, &mut Scene::default());
    assert_eq!(*told.lock().unwrap(), [true, false, true]);
}

/// A view told how text is shown: at its first frame, then only when it changes.
struct TextTold(Arc<std::sync::Mutex<Vec<bool>>>);

impl ui_workbench::Viewer for TextTold {
    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}

    fn placed(&self) -> Option<&dyn ui_workbench::Placed> {
        Some(self)
    }

    fn placed_mut(&mut self) -> Option<&mut dyn ui_workbench::Placed> {
        Some(self)
    }
}

impl ui_workbench::Placed for TextTold {
    fn set_text_options(&mut self, options: &ui_workbench::TextOptions) {
        self.0.lock().unwrap().push(options.word_wrap);
    }
}

#[test]
fn a_view_is_told_how_text_is_shown_when_it_changes() {
    let _turn = crate::text_options::TEST_TURN.locked();
    let mut wb = workbench();
    let told: Arc<std::sync::Mutex<Vec<bool>>> = Arc::default();
    let mut doc = Document::new("");
    doc.mark_saved(PathBuf::from("/virtual/text-options"));
    let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
    tab.viewer = Some(TabViewer::new(
        Box::new(TextTold(Arc::clone(&told))),
        ("test", ui_workbench::ViewerKind::Replace),
        ViewMode::Preview,
    ));
    wb.push_tab(tab);
    let mut text = TextSystem::new();
    let before = crate::text_options::current();
    wb.paint(&mut text, &mut Scene::default());
    wb.paint(&mut text, &mut Scene::default());
    assert_eq!(told.lock().unwrap().len(), 1, "told once at first");
    crate::text_options::set(ui_workbench::TextOptions { word_wrap: !before.word_wrap });
    wb.paint(&mut text, &mut Scene::default());
    crate::text_options::set(before);
    let told = told.lock().unwrap().clone();
    assert!(told.len() >= 2 && told[1] == !before.word_wrap, "told the change: {told:?}");
}

/// The bottom window's views are told when they're seen, as the tabs' are: the active one of
/// the window shown; hidden with it (a session's terminal there never sleeps while seen).
#[test]
fn the_bottom_window_s_views_are_told_when_they_re_seen() {
    use contracts::terminal::{RunInTerminal, TerminalPlace};
    let (mut wb, dir) = with_project("bottom-shown");
    let run = RunInTerminal {
        launch: agents::Launch::new("/bin/cat", &[], None),
        key: "bottom-session".into(),
        title: "Session".into(),
        icon: None,
        place: TerminalPlace::Bottom,
    };
    let host: &mut dyn workbench_model::WorkbenchHost = &mut wb;
    assert_eq!(host.ask(run), Some(true));
    paint(&mut wb);
    let shown = |wb: &Workbench| {
        wb.tools.windows.iter().flat_map(|w| &w.groups).flat_map(|g| &g.views).any(|v| v.shown)
    };
    assert!(shown(&wb), "its window shown: told");
    wb.set_bottom(None);
    paint(&mut wb);
    assert!(!shown(&wb), "hidden with its window");
    kernel::scratch::remove_all(&dir);
}

/// A tab's view is told it's the chosen one apart from being seen: the window hidden (or a
/// modal over it) and back changes only what's seen; another tab chosen changes both.
#[test]
fn a_view_is_told_chosen_apart_from_seen() {
    let (mut wb, dir) = with_project("chosen");
    let run = contracts::terminal::RunInTerminal {
        launch: agents::Launch::new("/bin/cat", &[], None),
        key: "chosen-session".into(),
        title: "Session".into(),
        icon: None,
        place: contracts::terminal::TerminalPlace::Editor,
    };
    let host: &mut dyn workbench_model::WorkbenchHost = &mut wb;
    assert_eq!(host.ask(run), Some(true));
    paint(&mut wb);
    let told = |wb: &Workbench| {
        let v = wb.tabs[wb.active].viewer.as_ref().unwrap();
        (v.active, v.shown)
    };
    assert_eq!(told(&wb), (Some(true), true));
    wb.set_occluded(true);
    paint(&mut wb);
    assert_eq!(told(&wb), (Some(true), false), "covered: still the chosen one");
    wb.set_occluded(false);
    paint(&mut wb);
    assert_eq!(told(&wb), (Some(true), true));
    let session = wb.active;
    wb.open_file(&dir.join("a.txt")).unwrap();
    paint(&mut wb);
    let v = wb.tabs[session].viewer.as_ref().unwrap();
    assert_eq!((v.active, v.shown), (Some(false), false), "another tab chosen");
    kernel::scratch::remove_all(&dir);
}

/// The terminal's hint points at the session's own tab, not whichever is active: another
/// tab chosen, it still rings the session's.
#[test]
fn a_session_s_hint_points_at_its_own_tab() {
    let (mut wb, dir) = with_project("hint-tab");
    let run = contracts::terminal::RunInTerminal {
        launch: agents::Launch::new("/bin/cat", &[], None),
        key: "hint-tab-session".into(),
        title: "Session".into(),
        icon: None,
        place: contracts::terminal::TerminalPlace::Editor,
    };
    let host: &mut dyn workbench_model::WorkbenchHost = &mut wb;
    assert_eq!(host.ask(run), Some(true));
    // Its hint, asked by the sleeping at the window's poll.
    wb.poll_viewers();
    let session = wb.active;
    wb.open_file(&dir.join("a.txt")).unwrap();
    paint(&mut wb);
    assert_ne!(wb.active, session, "another tab chosen");
    let tab = wb.tab_strip.bar.tab_rect(session).unwrap();
    let notch = wb.cards.hint.card.notch().expect("pointing at a tab");
    assert!(notch.x >= tab.min_x() && notch.x <= tab.max_x(), "at the session's own tab");
    kernel::scratch::remove_all(&dir);
}

/// "Wake Up" chosen on a tab behind others brings that tab to the front (its view asks);
/// a tab whose icon changes at its poll while behind others is drawn again.
#[test]
fn a_tab_row_can_bring_its_tab_to_the_front() {
    let (mut wb, dir) = with_project("tab-front");
    let run = contracts::terminal::RunInTerminal {
        launch: agents::Launch::new("/bin/cat", &[], None),
        key: "front-session".into(),
        title: "Session".into(),
        icon: None,
        place: contracts::terminal::TerminalPlace::Editor,
    };
    let host: &mut dyn workbench_model::WorkbenchHost = &mut wb;
    assert_eq!(host.ask(run), Some(true));
    let session = wb.active;
    wb.open_file(&dir.join("a.txt")).unwrap();
    paint(&mut wb);
    assert_ne!(wb.active, session);
    let doc = wb.tab_id(session).get();
    let mut text = TextSystem::new();
    wb.run_tab_view_menu(&mut text, &format!("{doc}:wake-now"));
    assert_eq!(wb.active, session, "brought to the front");
    // Another row ("Put to Sleep"): acts where the tab is.
    wb.open_file(&dir.join("a.txt")).unwrap();
    let other = wb.active;
    wb.run_tab_view_menu(&mut text, &format!("{doc}:sleep-now"));
    assert_eq!(wb.active, other, "left where it is");
    kernel::scratch::remove_all(&dir);
}

/// A view whose tab icon changes at its first poll once told to doze (as a session falling
/// asleep): told by the test, so nothing else moves it.
struct Dozing {
    asleep: bool,
    told: Arc<std::sync::atomic::AtomicBool>,
}

impl ui_workbench::Viewer for Dozing {
    fn in_tab(&self) -> Option<&dyn ui_workbench::InTab> {
        Some(self)
    }

    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}
    fn poll(&mut self) -> bool {
        let told = self.told.load(std::sync::atomic::Ordering::SeqCst);
        let changed = told && !self.asleep;
        self.asleep = told;
        changed
    }
}

impl ui_workbench::InTab for Dozing {
    fn tab_icon(&self) -> Option<&'static str> {
        self.asleep.then_some("moon")
    }
}

/// A tab behind others whose icon changes at its poll is drawn again (the tab bar shows it).
#[test]
fn a_hidden_tab_s_new_icon_is_drawn() {
    let (mut wb, dir) = with_project("hidden-icon");
    let mut doc = Document::new("");
    doc.mark_saved(PathBuf::from("/virtual/dozing"));
    let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
    let told = Arc::new(std::sync::atomic::AtomicBool::new(false));
    tab.viewer = Some(TabViewer::new(
        Box::new(Dozing { asleep: false, told: Arc::clone(&told) }),
        ("test", ui_workbench::ViewerKind::Replace),
        ViewMode::Preview,
    ));
    wb.push_tab(tab);
    wb.open_file(&dir.join("a.txt")).unwrap();
    paint(&mut wb);
    // The project's own work (opened just now) settled first: what changes next is the tab's.
    let settled = kernel::eventually::Wait::up_to(std::time::Duration::from_secs(30))
        .steady(std::time::Duration::from_millis(300), || wb.poll_viewers());
    assert!(!settled, "the project's work kept asking for frames");
    told.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(wb.poll_viewers(), "its icon changed: a frame");
    assert!(!wb.poll_viewers(), "nothing more");
    kernel::scratch::remove_all(&dir);
}

/// A hint about a tab finds it in another editor group too (the tab it names, not the
/// current group's).
#[test]
fn a_hint_finds_its_tab_in_another_group() {
    let (mut wb, dir) = with_project("hint-group");
    wb.open_file(&dir.join("a.txt")).unwrap();
    let run = contracts::terminal::RunInTerminal {
        launch: agents::Launch::new("/bin/cat", &[], None),
        key: "group-session".into(),
        title: "Session".into(),
        icon: None,
        place: contracts::terminal::TerminalPlace::Editor,
    };
    let host: &mut dyn workbench_model::WorkbenchHost = &mut wb;
    assert_eq!(host.ask(run), Some(true));
    // Its hint, asked by the sleeping at the window's poll.
    wb.poll_viewers();
    let session = wb.active;
    assert!(wb.split_tab(session, Split::Right, true), "moved to a group of its own");
    paint(&mut wb);
    let moved_to = wb.editors.current;
    wb.focus_group(1 - moved_to);
    paint(&mut wb);
    assert_ne!(wb.editors.current, moved_to, "another group current");
    let group = &wb.editors.groups[moved_to];
    let i = group
        .tabs
        .iter()
        .position(|t| t.doc.path().and_then(Path::file_stem).is_some_and(|n| n == "group-session"));
    let tab = group.tab_bar.tab_rect(i.unwrap()).unwrap();
    let notch = wb.cards.hint.card.notch().expect("pointing at its tab");
    assert!(notch.x >= tab.min_x() && notch.x <= tab.max_x(), "at its tab, in its group");
    kernel::scratch::remove_all(&dir);
}

/// The tests needing a module of their own (plan 109).
#[path = "../../integration/workbench/viewers.rs"]
mod integration;

/// A view's menu row naming a command shows the keys that command has now (the keymap's,
/// changed by the user or not); keys the row writes itself win.
#[test]
fn a_view_row_shows_its_command_s_keys() {
    let look =
        ui_workbench::RowLook { keys_of: Some(crate::commands::PASTE.0), ..Default::default() };
    assert_eq!(row_keys(None, look), crate::commands::shortcut_label(crate::commands::PASTE));
    assert!(row_keys(None, look).is_some(), "Paste has keys");
    assert_eq!(row_keys(Some("F5".into()), look).as_deref(), Some("F5"));
    assert_eq!(row_keys(None, ui_workbench::RowLook::default()), None);
}

/// A file asked to open (`ViewerAction::Open`) opens at its place (0-based line and column),
/// read on a worker; browsed or kept, the same tab for now (plan 117a).
#[test]
fn a_file_asked_to_open_opens_at_its_place() {
    let (mut wb, dir) = with_project("asked");
    std::fs::write(dir.join("b.txt"), "l0\nl1\nl2 x\n").unwrap();
    let mut text = TextSystem::new();
    let asked = workbench_model::FileOpening::of(dir.join("b.txt")).at(2, Some(1)).provisional();
    wb.viewer_action(&mut text, ui_workbench::ViewerAction::Open(asked));
    let at_place = |wb: &Workbench| {
        wb.tabs.get(wb.active).is_some_and(|t| {
            t.doc.path() == Some(dir.join("b.txt").as_path())
                && t.doc.selections().primary().head == 7
        })
    };
    assert!(wait(|| {
        paint(&mut wb);
        at_place(&wb)
    }));
    assert_eq!(wb.focus.owner, Focus::Editor);
}

/// A link a view opens on the release (a preview's link clicked): its file reaches the app,
/// never lost on the way.
#[test]
fn a_link_opened_on_the_release_reaches_the_app() {
    let mut wb = workbench();
    let (dir, _held) = scratch("link-release");
    let target = dir.join("other.md");
    std::fs::write(&target, "other\n").unwrap();
    wb.actions.held_view =
        Some(ui_workbench::ViewerAction::OpenLink(target.to_string_lossy().into_owned()));
    wb.take_viewer_action(&mut TextSystem::new());
    assert!(matches!(wb.take_request(), Some(MouseResult::Open(p)) if p == target));
}

/// A view that keeps whether it was last drawn with the keyboard.
struct Keyed(Arc<std::sync::atomic::AtomicBool>);

impl ui_workbench::Viewer for Keyed {
    fn paint(&mut self, p: ui_workbench::ViewerPaint<'_>) {
        self.0.store(p.focused, std::sync::atomic::Ordering::SeqCst);
    }
}

/// A tab's view is drawn with the keyboard only while the editor has it: the focus in a side
/// or a bottom panel draws it without (a terminal's cursor, a field's caret: one caret in the
/// window), and back in the editor, with it again.
#[test]
fn a_tab_s_view_has_the_keyboard_only_while_the_editor_has_it() {
    let mut wb = workbench();
    let keyed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut doc = Document::new("");
    doc.mark_saved(PathBuf::from("/virtual/keyed"));
    let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
    tab.viewer = Some(TabViewer::new(
        Box::new(Keyed(Arc::clone(&keyed))),
        ("test", ui_workbench::ViewerKind::Replace),
        ViewMode::Preview,
    ));
    wb.push_tab(tab);
    let has_keys = || keyed.load(std::sync::atomic::Ordering::SeqCst);
    wb.focus.owner = Focus::Editor;
    paint(&mut wb);
    assert!(has_keys(), "the editor has the keyboard");
    wb.focus.owner = Focus::Panel;
    paint(&mut wb);
    assert!(!has_keys(), "the bottom panel has it");
    wb.focus.owner = Focus::Side(ui_workbench::Dock::Left);
    paint(&mut wb);
    assert!(!has_keys(), "a side panel has it");
    wb.focus.owner = Focus::Editor;
    paint(&mut wb);
    assert!(has_keys(), "back in the editor");
}
