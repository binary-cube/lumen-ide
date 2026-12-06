use super::*;

/// A view saying it moves, forever (a part that would spin frames).
struct Moving;

impl ui_workbench::Viewer for Moving {
    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}

    fn upkeep(&self) -> Option<&dyn ui_workbench::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_workbench::Upkeep> {
        Some(self)
    }
}

impl ui_workbench::Upkeep for Moving {
    fn is_animating(&self) -> bool {
        true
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
    let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.code_font.clone(), None));
    tab.viewer = viewer.map(|v| {
        TabViewer::new(v, ("moving-view", ui_workbench::ViewerKind::Replace), ViewMode::Preview)
    });
    tab
}

/// Only what's on screen is asked whether it moves: a tab behind another moves for nobody;
/// brought to the front, it's asked, and named among the parts moving.
#[test]
fn only_what_is_shown_is_asked_whether_it_moves() {
    let mut wb = workbench();
    let moving = tab(&wb, "moving", Some(Box::new(Moving)));
    wb.push_tab(moving);
    let plain = tab(&wb, "plain", None);
    wb.push_tab(plain);
    assert_eq!(wb.tabs.len(), 2);
    wb.active = 1;
    assert!(!wb.moving_parts().contains(&"moving-view"), "behind another tab: not asked");
    wb.active = 0;
    assert!(wb.animating());
    assert!(wb.moving_parts().contains(&"moving-view"), "in front: asked, by its name");
}

/// The empty screen's projects list is asked for frames while it shows (its folds slide, a
/// drag scrolls it, its bar fades), and not once a tab covers it.
#[test]
fn the_empty_screen_s_list_is_asked_while_it_shows() {
    let mut wb = workbench();
    let asked = |wb: &Workbench| {
        let mut names = Vec::new();
        let _ = wb.each_frame_asker(|a| {
            names.push(a.name);
            std::ops::ControlFlow::Continue(())
        });
        names.contains(&"home")
    };
    assert!(wb.home_visible());
    assert!(asked(&wb), "the empty screen: its list asked");
    let plain = tab(&wb, "plain", None);
    wb.push_tab(plain);
    assert!(!wb.home_visible());
    assert!(!asked(&wb), "a tab over it: not asked");
}
