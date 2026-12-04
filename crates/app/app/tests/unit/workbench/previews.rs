use super::*;

/// A view of a sample module, offered only on request, for `.page` files.
#[derive(Debug, Default)]
struct OnRequest(Arc<std::sync::Mutex<Vec<String>>>);

/// The view, its commands kept (shared with the test).
struct Shown(Arc<std::sync::Mutex<Vec<String>>>);

impl ui_workbench::Viewer for Shown {
    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}

    fn in_tab(&self) -> Option<&dyn ui_workbench::InTab> {
        Some(self)
    }

    fn command(&mut self, id: &str) -> bool {
        self.0.lock().unwrap().push(id.to_owned());
        true
    }
}

impl ui_workbench::InTab for Shown {
    fn corner(&self) -> Vec<ui_workbench::corner_bar::CornerItem> {
        use ui_workbench::corner_bar::{CornerButton, CornerItem};
        vec![
            CornerItem {
                id: "sample.toggle",
                button: CornerButton { icon: "eye", ..Default::default() },
                tooltip: "Toggle".into(),
            },
            CornerItem {
                id: "sample.choose",
                button: CornerButton { icon: "globe", menu: true, ..Default::default() },
                tooltip: "Choose".into(),
            },
        ]
    }

    fn corner_menu(&self, id: &str) -> Vec<ui_workbench::ViewMenuEntry> {
        vec![ui_workbench::ViewMenuEntry::item(format!("{id}.one"), "One")]
    }
}

impl ui_workbench::ViewerProvider for OnRequest {
    fn id(&self) -> &'static str {
        "sample-preview"
    }

    fn on_request(&self) -> bool {
        true
    }

    fn kind(&self, path: &Path) -> Option<ui_workbench::ViewerKind> {
        (path.extension()? == "page").then_some(ui_workbench::ViewerKind::Preview)
    }

    fn open(&self, _: &Path) -> std::io::Result<Box<dyn ui_workbench::Viewer>> {
        Ok(Box::new(Shown(Arc::clone(&self.0))))
    }
}

/// A file of its kind opens as text alone (the provider isn't asked); asked for, its preview is
/// set beside the text, Split; asked again, the same one stays. Another provider's id, or a
/// file not of its kind: nothing.
#[test]
fn a_preview_on_request_is_made_only_when_asked() {
    let scratch = kernel::Scratch::new("previews");
    let file = scratch.path().join("a.page");
    std::fs::write(&file, "<p>hi</p>").expect("written");
    let (mut support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    support.viewers.push(Arc::new(OnRequest::default()));
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_file(&file).expect("opened");
    assert!(wb.tabs[wb.active].viewer.is_none(), "text alone until asked");
    assert!(!wb.show_preview("another"), "no such provider");
    assert!(wb.show_preview("sample-preview"));
    let v = wb.tabs[wb.active].viewer.as_ref().expect("the preview set");
    assert_eq!((v.provider, v.mode), ("sample-preview", ViewMode::Split));
    assert!(wb.show_preview("sample-preview"), "asked again: the same one");
}

/// The view's own corner buttons follow the modes: one runs the view's command, one opens its
/// menu under it; each has its tooltip.
#[test]
fn a_view_s_corner_buttons_run_its_commands_and_menus() {
    let scratch = kernel::Scratch::new("previews-corner");
    let file = scratch.path().join("a.page");
    std::fs::write(&file, "<p>hi</p>").expect("written");
    let (mut support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let provider = OnRequest::default();
    let commands = Arc::clone(&provider.0);
    support.viewers.push(Arc::new(provider));
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_file(&file).expect("opened");
    assert!(wb.show_preview("sample-preview"));
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut render_api::Scene::default());
    let corner = wb.tabs[wb.active].viewer.as_ref().expect("the view").corner.clone();
    assert_eq!(corner.len(), 2, "its two buttons");
    let (toggle, choose) = (corner[0].0, corner[1].0);
    assert_eq!(wb.tooltip_at(toggle.center()).map(|t| t.label).as_deref(), Some("Toggle"));
    wb.mouse_down(&mut text, (toggle.center(), 1), (false, false, false));
    assert_eq!(*commands.lock().unwrap(), ["sample.toggle"]);
    wb.mouse_down(&mut text, (choose.center(), 1), (false, false, false));
    assert_eq!(*commands.lock().unwrap(), ["sample.toggle", "sample.choose"], "told first");
    assert!(wb.context_menu.is_open(), "then its menu under it");
}
