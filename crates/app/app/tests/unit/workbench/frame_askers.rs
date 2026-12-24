use super::*;

/// A view saying it moves, forever, while it's drawn (a part that would spin frames).
struct Moving;

impl ui_workbench::Viewer for Moving {
    fn paint(&mut self, p: ui_workbench::ViewerPaint<'_>) {
        p.scene.want_frame(kernel::time::now(), "moving-view");
    }
}

fn workbench() -> Workbench {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb
}

fn tab(wb: &Workbench, name: &str, viewer: Option<Box<dyn ui_workbench::Viewer>>) -> Tab {
    let mut doc = Document::new("");
    doc.mark_saved(PathBuf::from(format!("/virtual/{name}")));
    let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
    tab.viewer = viewer.map(|v| {
        TabViewer::new(v, ("moving-view", ui_workbench::ViewerKind::Replace), ViewMode::Preview)
    });
    tab
}

/// Only what's drawn asks for frames: a tab behind another moves for nobody; brought to the
/// front and drawn, it asks, and is named among the parts moving.
#[test]
fn only_what_is_drawn_asks_for_frames() {
    let mut wb = workbench();
    let (mut text, mut scene) = (TextSystem::new(), Scene::default());
    let mut paint = |wb: &mut Workbench| {
        scene.reset(kernel::Rgba::TRANSPARENT);
        wb.paint(&mut text, &mut scene);
    };
    let moving = tab(&wb, "moving", Some(Box::new(Moving)));
    wb.push_tab(moving);
    let plain = tab(&wb, "plain", None);
    wb.push_tab(plain);
    assert_eq!(wb.tabs.len(), 2);
    wb.active = 1;
    paint(&mut wb);
    assert!(!wb.moving_parts().contains(&"moving-view"), "behind another tab: not asked");
    wb.active = 0;
    paint(&mut wb);
    assert!(wb.animating());
    assert!(wb.moving_parts().contains(&"moving-view"), "in front: asked, by its name");
}

/// A view holding an open list it never says anything about: the list asks for its frames
/// itself while it's drawn.
struct Holding(ui_workbench::picker::Picker);

impl ui_workbench::Viewer for Holding {
    fn paint(&mut self, p: ui_workbench::ViewerPaint<'_>) {
        let ctx = ui_workbench::ds::Ctx::new(p.palette, p.scale);
        let mut pen =
            ui_workbench::ds::ScenePen { scene: p.scene, text: p.text, icons: p.icons, ds: &ctx };
        let anchor = Rect::new((p.bounds.min_x(), p.bounds.min_y()), (200.0, 24.0));
        self.0.paint(&mut pen, (anchor, p.bounds), "");
    }
}

fn holding() -> Box<dyn ui_workbench::Viewer> {
    let mut picker = ui_workbench::picker::Picker::default();
    let item = |n: &str| ui_workbench::picker::PickerItem { label: n.into(), ..Default::default() };
    picker.open(vec![item("one"), item("two")], None);
    Box::new(Holding(picker))
}

/// A list appearing in a view that never asks about it gets its frames until it's in place,
/// named by itself; behind another tab it isn't drawn, so it asks nothing.
#[test]
fn a_list_asks_for_its_own_frames_whoever_holds_it() {
    let clock = kernel::time::TestClock::stopped();
    let mut wb = workbench();
    let (mut text, mut scene) = (TextSystem::new(), Scene::default());
    let mut paint = |wb: &mut Workbench| {
        scene.reset(kernel::Rgba::TRANSPARENT);
        wb.paint(&mut text, &mut scene);
    };
    let held = tab(&wb, "held", Some(holding()));
    wb.push_tab(held);
    let plain = tab(&wb, "plain", None);
    wb.push_tab(plain);
    wb.active = 0;
    paint(&mut wb);
    assert!(wb.moving_parts().contains(&"picker"), "appearing: its frames asked");
    assert!(wb.animating());
    wb.active = 1;
    paint(&mut wb);
    assert!(!wb.moving_parts().contains(&"picker"), "behind another tab: nothing");
    wb.active = 0;
    paint(&mut wb);
    clock.advance(std::time::Duration::from_secs(2));
    paint(&mut wb);
    assert!(!wb.moving_parts().contains(&"picker"), "in place: no more frames");
}

/// A view whose parts wish a frame now (moving) and one for later (a hold ending).
struct Wishing;

impl ui_workbench::Viewer for Wishing {
    fn paint(&mut self, p: ui_workbench::ViewerPaint<'_>) {
        let now = kernel::time::now();
        p.scene.want_frame(now, "moving");
        p.scene.want_frame(now + std::time::Duration::from_millis(300), "later");
    }
}

/// What's wished for now is a movement (`animating`, paced), never scheduled again as a frame
/// for later; what's wished for later is, even once it came due (a render taking long).
#[test]
fn a_wish_for_later_is_scheduled_one_for_now_moves() {
    let clock = kernel::time::TestClock::stopped();
    let mut wb = workbench();
    let (mut text, mut scene) = (TextSystem::new(), Scene::default());
    let wishing = tab(&wb, "wishing", Some(Box::new(Wishing)));
    wb.push_tab(wishing);
    wb.active = 0;
    wb.paint(&mut text, &mut scene);
    let later: Vec<&str> = wb.later_wishes().map(|(by, _)| by).collect();
    assert_eq!(later, ["later"], "only the one for later is scheduled");
    assert!(wb.moving_parts().contains(&"moving"), "the one for now moves");
    clock.advance(std::time::Duration::from_secs(1));
    let still: Vec<&str> = wb.later_wishes().map(|(by, _)| by).collect();
    assert_eq!(still, ["later"], "come due before the next frame: still asked");
}

/// The windows over the editor and the window's own parts (a menu appearing, the code editor
/// drawn) ask for their own frames while they're drawn: the app asks none of them.
#[test]
fn a_menu_appearing_asks_for_its_own_frames() {
    let clock = kernel::time::TestClock::stopped();
    let mut wb = workbench();
    let (mut text, mut scene) = (TextSystem::new(), Scene::default());
    let mut paint = |wb: &mut Workbench| {
        scene.reset(kernel::Rgba::TRANSPARENT);
        wb.paint(&mut text, &mut scene);
    };
    paint(&mut wb);
    let item = ui_workbench::MenuEntry::Item {
        id: "a".into(),
        label: "A".into(),
        shortcut: None,
        icon: None,
        on: None,
        look: Default::default(),
    };
    wb.open_context_menu(vec![item], Point::new(100.0, 100.0));
    paint(&mut wb);
    assert!(wb.moving_parts().contains(&"context-menu"), "appearing: {:?}", wb.moving_parts());
    clock.advance(std::time::Duration::from_secs(2));
    paint(&mut wb);
    assert!(!wb.moving_parts().contains(&"context-menu"), "in place");
    assert!(!wb.animating(), "nothing moves: {:?}", wb.moving_parts());
}

/// A view wishing a redraw only (a blink, a clock), overdue already, and a frame for later
/// while it waits on something.
struct Redrawing;

impl ui_workbench::Viewer for Redrawing {
    fn paint(&mut self, p: ui_workbench::ViewerPaint<'_>) {
        let now = kernel::time::now();
        p.scene.want_redraw(now - std::time::Duration::from_millis(50), "blink");
        p.scene.want_frame(now + std::time::Duration::from_millis(300), "waiting");
    }
}

/// A redraw only is scheduled, even overdue, but never moves and polls nothing: the views are
/// polled only for a part waiting on something.
#[test]
fn a_redraw_only_never_moves_nor_polls() {
    let clock = kernel::time::TestClock::stopped();
    let mut wb = workbench();
    let (mut text, mut scene) = (TextSystem::new(), Scene::default());
    let redrawing = tab(&wb, "redrawing", Some(Box::new(Redrawing)));
    wb.push_tab(redrawing);
    wb.active = 0;
    wb.paint(&mut text, &mut scene);
    assert!(!wb.moving_parts().contains(&"blink"), "overdue, still no movement");
    assert!(wb.later_wishes().any(|(by, _)| by == "blink"), "a redraw is scheduled");
    let waiting = clock.now() + std::time::Duration::from_millis(300);
    assert_eq!(wb.poll_due(), Some(waiting), "only the waiting part polls the views");
}
