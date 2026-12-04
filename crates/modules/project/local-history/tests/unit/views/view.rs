use super::*;
use history_fs::DiskHistory;
use ui_components::TextEditing;
use ui_components::Upkeep;

use history::Retention;
use history::application::keep;

fn view_with(name: &str) -> (HistoryView, PathBuf) {
    let base = std::env::temp_dir().join(format!("history-view-{name}-{}", std::process::id()));
    kernel::scratch::remove_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let file = base.join("a.php");
    std::fs::write(&file, "v2").unwrap();
    let store = Arc::new(DiskHistory::new(base.join("history")));
    keep(
        (store.as_ref(), &Retention::default()),
        ("a.php", b"v1", RevisionKind::BeforeSave),
        1_000,
    )
    .unwrap();
    keep((store.as_ref(), &Retention::default()), ("a.php", b"v2", RevisionKind::Saved), 2_000)
        .unwrap();
    let mut view = HistoryView::default();
    view.set_data(&HistoryData {
        project: None,
        store,
        working: std::sync::Arc::new(history_fs::LocalFiles { disk: &crate::DISK }),
        path: "a.php".into(),
        file,
    });
    read(&mut view);
    (view, base)
}

/// The versions' read (on a worker) waited for.
fn read(view: &mut HistoryView) {
    kernel::eventually::until(std::time::Duration::from_secs(10), || {
        if !(view.reading()) {
            return true;
        }
        view.take_read();
        false
    });
}

/// The fixed tab follows the active file: its versions read; one outside the project (or
/// no project): said so, no list; a view's tab in front changes nothing.
#[test]
fn the_fixed_tab_follows_the_active_file() {
    let (_, base) = view_with("follow");
    let project = kernel::ProjectId::new();
    let store = Arc::new(DiskHistory::new(base.join("history")));
    let mut view = HistoryView::default();
    view.set_data(&FollowData {
        project: Some(project),
        root: base.clone(),
        store: Some(store),
        working: std::sync::Arc::new(history_fs::LocalFiles { disk: &crate::DISK }),
    });
    assert_eq!(view.shown, None, "nothing asked yet");
    // Drawn (it shows): the project's poll asks the active file.
    assert!(crate::follow::poll(project, || Some(base.join("a.php"))));
    assert!(view.follow_active());
    read(&mut view);
    assert_eq!(view.revisions().len(), 2);
    assert!(crate::follow::poll(project, || Some(PathBuf::from("/elsewhere/b.php"))));
    assert!(view.follow_active());
    assert_eq!((view.shown, view.revisions().len()), (Some(Shown::Outside), 0));
    // A view's tab in front (a version opened to compare): the file stays followed.
    assert!(!crate::follow::poll(project, || None));
    assert!(!view.follow_active());
    assert_eq!(view.shown, Some(Shown::Outside));
    let mut none = HistoryView::default();
    none.set_data(&FollowData {
        project: None,
        root: PathBuf::new(),
        store: None,
        working: std::sync::Arc::new(history_fs::LocalFiles { disk: &crate::DISK }),
    });
    assert_eq!(none.shown, Some(Shown::NoFile), "no project: said so");
    crate::follow::forget(project);
    kernel::scratch::remove_all(&base);
}

#[test]
fn versions_compare_with_the_file_and_come_back() {
    let (mut view, base) = view_with("compare");
    assert_eq!(view.revisions().len(), 2);
    // The newest matches the file now.
    assert_eq!(view.current, Some(view.revisions()[0].hash));
    let Some(ViewerAction::CompareBeside(input, title)) = compared(&mut view, 1) else {
        panic!("no comparison")
    };
    assert_eq!((input.left.1.as_str(), input.right.1.as_str()), ("v1", "v2"));
    assert!(title.starts_with("a.php · 1970-01-01"));
    // Brought back: the version read in the background (a click reads nothing).
    assert!(view.revert(1).is_none());
    let Some(ViewerAction::SetText { text, .. }) = prepared(&mut view) else { panic!("no revert") };
    assert_eq!(text, "v1");
    // The keyboard: ↓ selects, Enter compares.
    assert!(view.edit_key(ViewerKey::Down));
    assert!(view.edit_key(ViewerKey::Enter));
    assert!(matches!(prepared(&mut view), Some(ViewerAction::CompareBeside(..))));
    // Its action (its key, `r`, is the keymap's): the versions read again.
    assert!(view.command("reload"));
    read(&mut view);
    assert_eq!(view.revisions().len(), 2);
    assert!(!view.key('r'));
    kernel::scratch::remove_all(&base);
}

#[test]
fn a_row_scrolled_under_the_header_takes_no_clicks_there() {
    let (mut view, base) = view_with("clip");
    let mut text = text_layout::TextSystem::new();
    let mut scene = render_api::Scene::default();
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    let mut paint = |view: &mut HistoryView, text: &mut text_layout::TextSystem| {
        view.paint(ViewerPaint {
            bounds: Rect::new((0.0, 0.0), (900.0, 600.0)),
            scale: 1.0,
            text,
            scene: &mut scene,
            palette: &palette,
            icons: &icons,
            focused: false,
            waker: None,
        })
    };
    paint(&mut view, &mut text);
    // The first row, scrolled half out of the list.
    view.scroll = 20.0;
    paint(&mut view, &mut text);
    let list = view.list;
    let above = Point::new(list.min_x() + 40.0, list.min_y() - 4.0);
    assert_eq!(view.hit(above), None);
    assert_eq!(view.hit(Point::new(above.x, list.min_y() + 4.0)), Some(Hit::Row(0)));
    kernel::scratch::remove_all(&base);
}

/// What the view prepared in the background (a comparison being read).
fn prepared(view: &mut HistoryView) -> Option<ViewerAction> {
    kernel::eventually::until(std::time::Duration::from_secs(10), || {
        if !(view.opening.is_busy()) {
            return true;
        }
        view.poll();
        false
    });
    view.take_action()
}

fn compared(view: &mut HistoryView, i: usize) -> Option<ViewerAction> {
    view.compare(i);
    prepared(view)
}

/// The versions' scrollbar: its thumb pressed (it shows after a scroll) and dragged down
/// scrolls the list; let go, the moves no longer reach it.
#[test]
fn the_versions_scroll_by_their_thumb() {
    let (mut view, base) = view_with("thumb");
    let revision = view.revisions[0].clone();
    view.revisions = vec![revision; 80];
    let mut text = text_layout::TextSystem::new();
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    let mut paint = |view: &mut HistoryView| {
        view.paint(ViewerPaint {
            bounds: Rect::new((0.0, 0.0), (900.0, 600.0)),
            scale: 1.0,
            text: &mut text,
            scene: &mut render_api::Scene::default(),
            palette: &palette,
            icons: &icons,
            focused: false,
            waker: None,
        })
    };
    paint(&mut view);
    // A scroll shows the bar (it hides at rest).
    assert!(view.scroll(0.0, 1.0));
    paint(&mut view);
    let list = view.list;
    let edge = list.max_x() + 10.0;
    let thumb = Point::new(edge, list.min_y() + 6.0);
    view.hover(thumb);
    assert!(view.click(thumb).is_none(), "the thumb takes the press");
    let before = view.scroll;
    assert!(view.drag(Point::new(edge, list.min_y() + 120.0)), "the list follows");
    assert!(view.scroll > before);
    view.release();
    assert!(!view.drag(Point::new(edge, list.min_y() + 200.0)), "let go: not held");
    // Shown after the scroll, the bar fades at its own pace: the frame it wants is told
    // through the controls, as the paint left them.
    paint(&mut view);
    assert!(view.frame_deadline().is_some(), "the bar's fade asks for a frame");
    kernel::scratch::remove_all(&base);
}
