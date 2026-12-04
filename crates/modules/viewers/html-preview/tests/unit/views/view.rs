use super::*;
use ui_components::{InTab, WebEngine, WebEvent, WebSource, WebView};

fn view(path: &str) -> HtmlPreview {
    let mut view = HtmlPreview::new(std::path::Path::new(path), Chosen::default());
    view.area = Rect::new((0.0, 0.0), (400.0, 300.0));
    view
}

/// Its page: the file's folder and name, scripts on, any engine; a save makes it again.
#[test]
fn its_page_is_its_file_s_folder_made_again_when_saved() {
    let mut view = view("/site/my page.html");
    let page = view.web_page().expect("a page");
    let WebSource::File { root, entry, scripts } = &page.source else { panic!("a file's page") };
    assert_eq!(
        (root.as_ref(), entry.as_ref(), *scripts),
        (std::path::Path::new("/site"), "my%20page.html", true)
    );
    assert_eq!(page.engine, WebEngine::Any);
    ui_components::FileView::set_unsaved(&mut view, true);
    ui_components::FileView::set_unsaved(&mut view, false);
    assert_ne!(view.web_page().expect("a page").id, page.id, "saved: another page");
}

/// The scripts' button turns them off (another page, without them); the engine chosen is the
/// page's; both are kept for the file and found again by its next view.
#[test]
fn choices_make_the_page_again_and_are_kept() {
    let chosen = Chosen::default();
    let mut view = HtmlPreview::new(std::path::Path::new("/a.html"), Arc::clone(&chosen));
    view.area = Rect::new((0.0, 0.0), (400.0, 300.0));
    let first = view.web_page().expect("a page").id;
    assert!(view.command(SCRIPTS));
    assert!(view.command(ENGINE_SYSTEM));
    let page = view.web_page().expect("a page");
    assert_ne!(page.id, first);
    assert!(matches!(page.source, WebSource::File { scripts: false, .. }));
    assert_eq!(page.engine, WebEngine::System);
    let again = HtmlPreview::new(std::path::Path::new("/a.html"), chosen);
    assert_eq!(again.preview.choices().engine, EngineChoice::System, "kept for the file");
}

/// No engine could make it: its page still asked (made once an engine comes), its word in its
/// place; a link leaving the folder goes to the browser; another page's word is ignored.
#[test]
fn a_failed_page_and_a_link_out() {
    let mut view = view("/a.html");
    let id = view.preview.id();
    view.web_event(id + 1, WebEvent::Failed);
    assert!(view.web_page().is_some(), "another page's word: ignored");
    view.web_event(id, WebEvent::OpenLink("https://example.org/".into()));
    assert_eq!(view.take_action(), Some(ViewerAction::OpenLink("https://example.org/".into())));
    view.web_event(id, WebEvent::Failed);
    assert_eq!(view.preview.state(), PageState::Failed);
    assert_eq!(view.web_page().map(|p| p.id), Some(id), "still asked: made once an engine comes");
    view.web_event(id, WebEvent::Shown);
    assert_eq!(view.preview.state(), PageState::Shown, "the engine came: shown");
}

/// Its corner: ↻ and the scripts (lit while on); the engine's and "Open In"'s menus, kept for
/// a button showing them, ask the host first. The engine's rows: one missing here greyed out, the one shown checked. "Open
/// In": the default marked, no row doubling it; while they're looked for, a greyed row.
#[test]
fn its_corner_and_menus() {
    let mut view = view("/a.html");
    let corner = view.corner();
    let ids: Vec<&str> = corner.iter().map(|c| c.id).collect();
    assert_eq!(ids, [RELOAD, SCRIPTS], "its own: the browsers follow, the file's corner's");
    assert!(corner[1].button.on);
    let before = view.web_page().expect("a page").id;
    assert!(view.command(RELOAD));
    assert_ne!(view.web_page().expect("a page").id, before, "reloaded: made again");
    assert!(view.command(OPEN_IN));
    assert!(matches!(view.take_action(), Some(ViewerAction::WithHost(_))), "asks the host");
    {
        let mut facts = kernel::sync::Locked::locked(&*view.told);
        facts.engines =
            workbench_model::WebEngines { own: false, own_downloadable: false, system: true };
        facts.browsers = None;
    }
    let looks = |rows: &[ui_components::ViewMenuEntry]| -> Vec<(String, bool, bool)> {
        rows.iter()
            .filter_map(|r| match r {
                ui_components::ViewMenuEntry::Item { id, look, .. } => {
                    Some((id.clone(), look.disabled, look.checked))
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(
        looks(&view.corner_menu(ENGINE)),
        [(ENGINE_OWN.to_owned(), true, false), (ENGINE_SYSTEM.to_owned(), false, true)]
    );
    let looking = looks(&view.corner_menu(OPEN_IN));
    assert_eq!(looking.len(), 2, "the default, then a greyed row: {looking:?}");
    assert!(looking[1].1);
    kernel::sync::Locked::locked(&*view.told).browsers = Some(vec![
        contracts::browsers::BrowserChoice {
            id: "one".into(),
            name: "One".into(),
            default: true,
            icon: None,
        },
        contracts::browsers::BrowserChoice {
            id: "two".into(),
            name: "Two".into(),
            default: false,
            icon: None,
        },
    ]);
    let ids: Vec<String> = looks(&view.corner_menu(OPEN_IN)).into_iter().map(|r| r.0).collect();
    assert_eq!(ids, [format!("{OPEN_WITH}one"), format!("{OPEN_WITH}two")]);
    assert!(view.command(&format!("{OPEN_WITH}two")));
    assert!(
        matches!(view.take_action(), Some(ViewerAction::WithHost(_))),
        "opened through the host"
    );
}

/// Put to sleep by hand once its page is drawn: its picture asked for, then no page while it
/// sleeps (the moon on its tab); a click wakes it, its page made again (another id). Before
/// its page is drawn, it can't sleep (refused, said).
#[test]
fn it_sleeps_and_wakes_as_a_web_page_does() {
    use ui_components::sleep::{ASLEEP_ICON, SLEEP_ACTION};
    let mut view = view("/a.html");
    view.poll();
    assert!(view.command(SLEEP_ACTION));
    assert_eq!(view.take_notifications().len(), 1, "no page drawn yet: refused, said");
    let id = view.preview.id();
    view.web_event(id, WebEvent::Shown);
    view.poll();
    assert!(view.command(SLEEP_ACTION));
    assert!(view.web_page().is_some_and(|p| p.freeze), "its picture asked for");
    view.web_event(id, WebEvent::Picture(None));
    assert!(view.web_page().is_none(), "asleep: no page");
    assert_eq!(view.tab_icon(), Some(ASLEEP_ICON));
    let mods = ui_components::PressMods::default();
    ui_components::Pointing::pointer_down(&mut view, kernel::Point::new(10.0, 10.0), 1, mods);
    let page = view.web_page().expect("woken: a page again");
    assert_ne!(page.id, id);
    assert!(!page.freeze);
}

/// Opened in a project: served from it (its entry its path there); its sleeping's project told.
#[test]
fn in_a_project_it_is_served_from_the_project() {
    let mut view = view("/proj/site/a.html");
    let data = ui_components::Restored {
        project: Some(std::path::PathBuf::from("/proj")),
        ..ui_components::Restored::default()
    };
    view.set_data(&data);
    let page = view.web_page().expect("a page");
    let WebSource::File { root, entry, .. } = &page.source else { panic!("a file's page") };
    assert_eq!((root.as_ref(), entry.as_ref()), (std::path::Path::new("/proj"), "site/a.html"));
}

/// A save while it falls asleep makes its page again and keeps it awake (the old page's
/// picture would never come).
#[test]
fn a_save_while_falling_asleep_keeps_it_awake() {
    use ui_components::sleep::{SLEEP_ACTION, Slumber};
    let mut view = view("/a.html");
    let id = view.preview.id();
    view.web_event(id, WebEvent::Shown);
    view.poll();
    assert!(view.command(SLEEP_ACTION));
    assert!(matches!(view.sleep.slumber(), Slumber::Freezing(_)));
    ui_components::FileView::set_unsaved(&mut view, true);
    ui_components::FileView::set_unsaved(&mut view, false);
    assert!(matches!(view.sleep.slumber(), Slumber::Awake), "made again: awake");
}

/// An engine chosen for its page elsewhere (the tab's "Open In ›") is followed at its poll:
/// its page made again by it.
#[test]
fn an_engine_chosen_elsewhere_is_followed() {
    let chosen = Chosen::default();
    let mut view = HtmlPreview::new(std::path::Path::new("/a.html"), Arc::clone(&chosen));
    view.area = Rect::new((0.0, 0.0), (400.0, 300.0));
    let id = view.web_page().expect("a page").id;
    kernel::sync::Locked::locked(&*chosen)
        .entry(std::path::PathBuf::from("/a.html"))
        .or_default()
        .engine = EngineChoice::System;
    view.poll();
    let page = view.web_page().expect("a page");
    assert_eq!(page.engine, WebEngine::System);
    assert_ne!(page.id, id);
}
