use super::*;

/// A sample module's corner button for pages.
const SAMPLE: workbench_model::FileCornerContribution = workbench_model::FileCornerContribution {
    id: "sample.corner",
    extensions: &["html"],
    icon: "eye",
    tooltip_key: "sample.corner_tip",
    command: command_model::CommandId("sample.corner_open"),
    menu: None,
    rows: None,
};

fn workbench() -> Workbench {
    let (mut support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    support.file_corners = vec![SAMPLE];
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb
}

fn open(wb: &mut Workbench, name: &str) {
    let mut doc = Document::new("<p>hi</p>\n");
    doc.mark_saved(PathBuf::from(format!("/virtual/{name}")));
    let tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
    wb.push_tab(tab);
    wb.active = wb.tabs.len() - 1;
}

/// A file of its extension shows the module's button in the editor's corner (nothing else
/// made); a click on it runs the module's command; another file shows none.
#[test]
fn a_file_s_corner_button_runs_its_module_s_command() {
    let mut wb = workbench();
    let mut text = TextSystem::new();
    open(&mut wb, "page.html");
    wb.paint(&mut text, &mut render_api::Scene::default());
    let hit = wb.tabs[wb.active].corner.first().cloned().expect("the button drawn");
    let rect = hit.rect;
    assert_eq!(hit.corner.id, SAMPLE.id);
    let tip = wb.tooltip_at(rect.center()).expect("its tooltip");
    assert_eq!(tip.label, i18n::t(SAMPLE.tooltip_key));
    let clicked = wb.mouse_down(&mut text, (rect.center(), 1), (false, false, false));
    assert!(matches!(clicked, MouseResult::Command(c) if c == SAMPLE.command.0), "{clicked:?}");
    // The find bar open: it stands where the button was, and takes its clicks.
    wb.tabs[wb.active].find_open = true;
    wb.paint(&mut text, &mut render_api::Scene::default());
    assert!(wb.tabs[wb.active].corner.is_empty(), "under the find bar: not drawn");
    wb.tabs[wb.active].find_open = false;
    open(&mut wb, "notes.txt");
    wb.paint(&mut text, &mut render_api::Scene::default());
    assert!(wb.tabs[wb.active].corner.is_empty(), "not one of its files");
}

/// A list of a sample module's rows, keeping what was run.
#[derive(Default)]
struct Rows(std::sync::Mutex<Vec<String>>);

impl workbench_model::MenuList for Rows {
    fn rows(
        &self,
        _: &dyn workbench_model::WorkbenchHost,
        context: &workbench_model::ActionContext,
    ) -> Vec<workbench_model::ListedRow> {
        let name =
            context.file().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
        vec![workbench_model::ListedRow {
            label: "Show".into(),
            argument: name.unwrap_or_default(),
            icon: None,
        }]
    }

    fn run(&self, _: &mut dyn workbench_model::WorkbenchHost, argument: &str) -> bool {
        self.0.lock().unwrap().push(argument.to_owned());
        false
    }
}

/// A corner button with a menu opens it under itself (its rows made for the active file); a
/// row chosen is run by its list.
#[test]
fn a_corner_button_s_menu_opens_and_runs_its_rows() {
    let rows = Arc::new(Rows::default());
    let corner = workbench_model::FileCornerContribution { menu: Some(rows.clone()), ..SAMPLE };
    let (mut support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    support.file_corners = vec![corner.clone()];
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    let mut text = TextSystem::new();
    open(&mut wb, "page.html");
    wb.paint(&mut text, &mut render_api::Scene::default());
    let rect = wb.tabs[wb.active].corner.first().map(|h| h.rect).expect("the button drawn");
    let clicked = wb.mouse_down(&mut text, (rect.center(), 1), (false, false, false));
    assert!(matches!(clicked, MouseResult::Redraw), "{clicked:?}");
    assert!(wb.menus.context.is_open(), "its menu under it");
    assert_eq!(wb.run_listed(&corner.row_id("page.html")), Some(false));
    assert_eq!(*rows.0.lock().unwrap(), ["page.html"]);
}

/// A corner showing its list's rows as buttons: one per row, each its row's icon and label;
/// a click runs that row.
#[test]
fn a_corner_s_rows_are_buttons_of_their_own() {
    let rows = Arc::new(Rows::default());
    let corner = workbench_model::FileCornerContribution { rows: Some(rows.clone()), ..SAMPLE };
    let (mut support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    support.file_corners = vec![corner];
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    let mut text = TextSystem::new();
    open(&mut wb, "page.html");
    wb.paint(&mut text, &mut render_api::Scene::default());
    let hit = wb.tabs[wb.active].corner.first().cloned().expect("its row's button");
    assert_eq!(hit.row.as_ref().map(|r| r.label.as_str()), Some("Show"));
    assert_eq!(wb.tooltip_at(hit.rect.center()).map(|t| t.label).as_deref(), Some("Show"));
    wb.mouse_down(&mut text, (hit.rect.center(), 1), (false, false, false));
    assert_eq!(*rows.0.lock().unwrap(), ["page.html"], "its row run");
}
