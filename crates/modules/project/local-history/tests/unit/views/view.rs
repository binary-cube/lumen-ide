use super::*;
use history_fs::DiskHistory;
use ui_components::TextEditing;

use history::application::keep;
use history::{Retention, RevisionKind};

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
    let revision = view.revisions[0].clone();
    let many = (0..40).map(|at| Revision { at, ..revision.clone() }).collect();
    view.set_revisions(many, None);
    paint(&mut view, &mut text);
    // The first row, scrolled half out of the list.
    view.list.scroll_to(20.0);
    paint(&mut view, &mut text);
    let list = view.area;
    let above = Point::new(list.min_x() + 40.0, list.min_y() - 4.0);
    assert_eq!(view.row_at(above), None);
    assert!(view.click(above).is_none());
    assert_eq!(view.list.chosen(), None, "a click above the list chooses nothing");
    assert_eq!(view.row_at(Point::new(above.x, list.min_y() + 4.0)), Some(0));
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
    view.set_revisions((0..80).map(|at| Revision { at, ..revision.clone() }).collect(), None);
    let mut text = text_layout::TextSystem::new();
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    // What its parts wished while drawn (its scrollbar asks for its own frames).
    let mut paint = |view: &mut HistoryView| {
        let mut scene = render_api::Scene::default();
        view.paint(ViewerPaint {
            bounds: Rect::new((0.0, 0.0), (900.0, 600.0)),
            scale: 1.0,
            text: &mut text,
            scene: &mut scene,
            palette: &palette,
            icons: &icons,
            focused: false,
            waker: None,
        });
        scene.frame_wish()
    };
    paint(&mut view);
    // A scroll shows the bar (it hides at rest).
    assert!(view.scroll(0.0, 1.0));
    paint(&mut view);
    let list = view.area;
    // In the margin right of the rows (as the page leaves it), not over them.
    let edge = (0..40)
        .map(|d| list.max_x() + 20.0 - d as f32)
        .find(|x| view.list.on_bar(Point::new(*x, list.min_y() + 6.0)))
        .expect("the bar beside the rows");
    assert!(edge > list.max_x(), "beside the rows: {edge} past {}", list.max_x());
    let thumb = Point::new(edge, list.min_y() + 6.0);
    view.hover(thumb);
    assert!(view.click(thumb).is_none(), "the thumb takes the press");
    let before = view.list.offset();
    assert!(view.drag(Point::new(edge, list.min_y() + 120.0)), "the list follows");
    assert!(view.list.offset() > before);
    view.release();
    assert!(!view.drag(Point::new(edge, list.min_y() + 200.0)), "let go: not held");
    // Shown after the scroll, the bar fades at its own pace: it asks for that frame itself
    // while it's drawn.
    assert!(paint(&mut view).due().is_some(), "the bar's fade asks for a frame");
    kernel::scratch::remove_all(&base);
}

/// "Revert" shows on the row under the mouse (and the one chosen), its column kept on the
/// others; a click on it brings that version back, a click beside it compares.
#[test]
fn revert_shows_on_the_row_under_the_mouse_and_brings_it_back() {
    let (mut view, base) = view_with("revert");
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
            focused: true,
            waker: None,
        })
    };
    paint(&mut view);
    let buttons = |view: &HistoryView| {
        let drawn = view.list.decorations_drawn();
        drawn.iter().filter(|(at, ..)| view.revert_at(at.center()).is_some()).count()
    };
    assert_eq!(buttons(&view), 0, "none at rest");
    // The older version's row under the mouse: its button shows.
    let (row, n) = view.list.drawn()[1];
    assert_eq!(n, 1);
    assert!(view.hover(Point::new(row.min_x() + 20.0, row.center().y)));
    paint(&mut view);
    assert_eq!(buttons(&view), 1);
    let drawn = view.list.decorations_drawn();
    let revert = drawn.iter().find(|(at, ..)| view.revert_at(at.center()).is_some());
    let (at, _, _) = *revert.unwrap();
    assert_eq!(view.revert_at(at.center()), Some(1));
    // Its size beside it; on the row without it, the size at the edge.
    let size = |row: usize| drawn.iter().find(|(r, n, _)| *n == row && r.max_x() < at.min_x());
    assert!(size(1).is_some(), "the size left of Revert");
    let edge = view.list.decorations_drawn().iter().find(|(_, n, _)| *n == 0).map(|d| d.0);
    assert!(edge.is_some_and(|e| e.max_x() >= at.max_x() - 1.0), "the other's at the edge");
    view.hover(at.center());
    assert_eq!(view.under.on_button, view.listed.at(1), "lit under the mouse");
    assert!(view.click(at.center()).is_none());
    let Some(ViewerAction::SetText { text, .. }) = prepared(&mut view) else { panic!("no revert") };
    assert_eq!(text, "v1");
    // Beside it: the row compared, and chosen (its button stays while it is).
    assert!(view.click(Point::new(row.min_x() + 20.0, row.center().y)).is_none());
    assert!(matches!(prepared(&mut view), Some(ViewerAction::CompareBeside(..))));
    view.hover(Point::new(-10.0, -10.0));
    paint(&mut view);
    assert_eq!(buttons(&view), 1, "the chosen row keeps it");
    // Another row chosen by the keys, not drawn since: a click where its size was drawn
    // compares it, never reverts it.
    let (other, _) = view.list.drawn()[0];
    let size = view.list.decorations_drawn().iter().find(|(_, n, k)| *n == 0 && *k == REVERT);
    let size = size.map(|d| d.0.center());
    view.edit_key(ViewerKey::Up);
    assert_eq!(size.and_then(|p| view.revert_at(p)), None, "its size, not a Revert");
    assert!(other.contains(size.unwrap_or_default()));
    // The mouse straight onto where the older one's button comes: lit at the paint that
    // draws it, a frame asked to show it.
    paint(&mut view);
    view.hover(at.center());
    assert_eq!(view.under.on_button, None, "not drawn yet");
    paint(&mut view);
    assert_eq!(view.under.on_button, view.listed.at(1), "lit once drawn");
    assert!(view.under.relit, "a frame asked to show it");
    // Cleared (the fixed tab without a file): nothing kept of the mouse.
    view.clear(Shown::NoFile);
    assert_eq!((view.under.hovered, view.under.on_button), (None, None));
    kernel::scratch::remove_all(&base);
}
