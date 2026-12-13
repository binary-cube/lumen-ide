use kernel::sync::Locked;
use kernel::work::Manual;

use super::*;
use crate::application::catalog::tests::{FakeStore, file};
use crate::application::editing::SAVE_PAUSE;

/// A manager over `store` (a project's too) on a clock of its own, its files read.
fn manager(store: &Arc<FakeStore>) -> (ManagerView, Arc<Manual>) {
    let manual = Arc::new(Manual::new());
    let runner: Arc<dyn kernel::work::Runner> = manual.clone();
    let state = Arc::new(State::default());
    let mut view = ManagerView::with_store((store.clone(), state), (true, runner));
    settle(&mut view, &manual);
    (view, manual)
}

/// Its work run until there's none left (the pause after a change passed).
fn settle(view: &mut ManagerView, manual: &Manual) {
    for _ in 0..10 {
        view.take_changes();
        manual.advance(SAVE_PAUSE * 2);
        if manual.run_all() == 0 && manual.waiting() == 0 {
            view.take_changes();
            return;
        }
    }
}

#[test]
fn the_first_template_is_chosen_and_its_fields_filled() {
    let store = Arc::new(FakeStore::default());
    store.global.locked().push(file("log", "console.log($1)"));
    let (view, _) = manager(&store);
    assert_eq!(view.abbreviations.text(), "log");
    assert_eq!(view.body.text(), "console.log($1)");
    assert_eq!(view.rows.first_entry().map(|k| k.scope), Some(Scope::Global));
}

/// A field typed in: the change saved after the pause, the editor's catalogs told.
#[test]
fn a_change_typed_is_saved_after_the_pause() {
    let store = Arc::new(FakeStore::default());
    store.global.locked().push(file("log", "console.log($1)"));
    let (mut view, manual) = manager(&store);
    view.description.set_text("Logs a value");
    view.edited();
    settle(&mut view, &manual);
    let written = store.global.locked().iter().map(|(_, text)| text.clone()).collect::<String>();
    assert!(written.contains("Logs a value"), "{written}");
    assert_eq!(view.seen_written, 1, "the catalogs read again once");
}

/// The bar writes the next place's number, and around what's chosen.
#[test]
fn the_bar_writes_numbered_places() {
    assert_eq!(view::next_place("a $1 ${2:x} $0"), 3);
    assert_eq!(view::next_place("plain"), 1);
    assert_eq!(view::escaped("a$b}"), "a\\$b\\}");
}

/// A new template from a selection: in the project, its body the text chosen.
#[test]
fn a_selection_becomes_a_new_template() {
    let store = Arc::new(FakeStore::default());
    let (mut view, manual) = manager(&store);
    view.new_holding(("<nav></nav>".to_owned(), Some("html".to_owned())));
    settle(&mut view, &manual);
    assert_eq!(view.body.text(), "<nav></nav>");
    assert_eq!(view.draft().unwrap().data.languages, ["html"]);
    assert_eq!(view.draft().map(|d| d.scope), Some(Scope::Project));
    assert_eq!(view.controls.focused(), Some(ABBREVIATIONS), "its abbreviation to write");
}

/// Where a template applies: anywhere, or one of its language's places (as the language
/// contributed them), chosen in the list under the field and saved.
#[test]
fn a_template_applies_in_its_language_s_places() {
    use code_intelligence::templates::{TemplateLanguage, places};
    let store = Arc::new(FakeStore::default());
    let text = "[[template]]\nabbreviations = [\"pubf\"]\nlanguages = [\"php\"]\nbody = \"x\"";
    store.global.locked().push(("php.toml".into(), text.into()));
    let manual = Arc::new(Manual::new());
    let runner: Arc<dyn kernel::work::Runner> = manual.clone();
    let state = Arc::new(State::default());
    let php =
        TemplateLanguage { language: "php", sample: "a.php", contexts: places::CODE, parents: &[] };
    state.use_languages(vec![php]);
    let mut view = ManagerView::with_store((store.clone(), state), (true, runner));
    settle(&mut view, &manual);
    let draft = view.draft().unwrap().data.clone();
    let ids: Vec<Option<String>> = view.place_choices(&draft).into_iter().map(|c| c.0).collect();
    let named = ["top", "statement", "class-body", "expression"].map(|i| Some(i.to_owned()));
    assert_eq!(ids[0], None, "anywhere first");
    assert_eq!(ids[1..], named);
    view.open_places();
    assert!(view.places.is_open());
    assert_eq!(view.controls.focused(), Some(PLACES), "the list has the keys");
    view.applies(Some("class-body".into()));
    settle(&mut view, &manual);
    let written = store.global.locked().iter().map(|(_, text)| text.clone()).collect::<String>();
    assert!(written.contains("context = \"class-body\""), "{written}");
}

/// The templates as a tree: their place, then their first language (folded at first, the
/// chosen one's open), each template on one row under it; a search opens every language.
#[test]
fn the_templates_are_grouped_by_place_then_language() {
    use list::RowKey;
    use ui_components::list_view::ListSource;
    use ui_components::tree_view::TreeSource;
    let store = Arc::new(FakeStore::default());
    let one = |abbreviation: &str, language: &str| {
        format!(
            "[[template]]\nabbreviations = [\"{abbreviation}\"]\nlanguages = [\"{language}\"]\nbody = \"x\"\n"
        )
    };
    let text = one("fn", "php") + &one("cl", "javascript") + &one("ff", "css");
    store.global.locked().push(("mixed.toml".into(), text));
    let (mut view, _) = manager(&store);
    let keys: Vec<(usize, RowKey)> =
        (0..view.rows.len()).map(|i| (view.rows.depth(i), view.rows.key(i))).collect();
    let language = |l: &str| RowKey::Language(Scope::Global, l.to_owned());
    let at = |k: &RowKey| keys.iter().position(|(_, key)| key == k).unwrap();
    assert_eq!(keys[0], (0, RowKey::Place(Scope::Project)), "the project's, empty, first");
    assert_eq!(keys[1], (0, RowKey::Place(Scope::Global)));
    assert!(at(&language("css")) < at(&language("javascript")), "languages by name");
    assert!(keys.iter().all(|(d, k)| matches!(k, RowKey::Entry(_)) == (*d == 2)));
    let chosen = view.draft().unwrap().data.languages[0].clone();
    assert_eq!(chosen, "css", "the first one shown chosen");
    assert!(!view.list.is_folded(&language("css")), "the chosen one's language open");
    assert!(view.list.is_folded(&language("php")), "the others folded");
    view.search.set_text("fn");
    view.after_part(Some(SEARCH));
    assert!(!view.list.is_folded(&language("php")), "what's found shows");
}

/// The list's scrollbar in a lane of its own beside the rows, never over them.
#[test]
fn the_list_s_scrollbar_is_beside_its_rows() {
    let store = Arc::new(FakeStore::default());
    let (mut view, _) = manager(&store);
    assert_eq!(view.list.list().look().bar_beside, Some(paint::BAR_LANE));
    // Drawn, the bar's lane ends clear of the separator beside the list (its handle too).
    let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
    let mut text = text_layout::TextSystem::new();
    let mut scene = render_api::Scene::default();
    ui_components::Viewer::paint(
        &mut view,
        ui_components::ViewerPaint {
            bounds: kernel::Rect::new((0.0, 0.0), (1000.0, 700.0)),
            scale: 1.0,
            text: &mut text,
            scene: &mut scene,
            palette: &palette,
            icons: &icons,
            focused: true,
            waker: None,
        },
    );
    let lane_end = view.list.list().bounds().max_x() + paint::BAR_LANE;
    let separator = view.edges[0].handle().min_x().min(view.edges[0].bounds().min_x());
    assert!(
        lane_end + 6.0 <= separator,
        "the bar's lane ends at {lane_end}, the separator at {separator}"
    );
}

/// The separator beside the list dragged: the list as wide as where it was let go.
#[test]
fn the_list_s_separator_is_dragged_to_a_width() {
    let store = Arc::new(FakeStore::default());
    let (mut view, _) = manager(&store);
    view.laid = (Rect::new((0.0, 0.0), (1400.0, 800.0)), 1.0);
    view.edges[0].set_bounds(Rect::new((296.0, 0.0), (8.0, 800.0)), 1.0);
    let held = view.with_controls(|c, parts| c.press(parts, Point::new(300.0, 400.0), 1));
    assert!(held.is_some(), "the separator took the press");
    assert!(ui_components::Viewer::drag(&mut view, Point::new(420.0, 400.0)));
    ui_components::Viewer::release(&mut view);
    assert_eq!(view.widths.0, 420.0);
    let palette = ui_components::Palette::dark();
    let ds = ui_components::ds::Ctx::new(&palette, 1.0);
    assert_eq!(view.columns(view.laid.0, &ds).0, 420.0, "laid out so");
}

/// The body's bar says what each button writes (its syntax as written, braces whole).
#[test]
fn the_bar_s_buttons_say_what_they_write() {
    let tips: Vec<String> = paint::inserts().into_iter().map(|i| i.tip).collect();
    assert!(tips.iter().all(|t| t.contains('$')), "{tips:?}");
    assert!(tips.iter().any(|t| t.contains("${1|")), "a choice's syntax kept: {tips:?}");
}

/// Every row has its icon: a place's own, a language's as its files have (told by the
/// language), a template's.
#[test]
fn every_row_has_its_icon() {
    use ui_components::list_view::{ListSource, RowIcon};
    let store = Arc::new(FakeStore::default());
    store.global.locked().push(file("log", "x"));
    let (mut view, _) = manager(&store);
    let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
    view.rows.find_icons((&icons, &palette));
    for i in 0..view.rows.len() {
        assert!(!matches!(view.rows.row(i).icon, RowIcon::None), "row {i} without an icon");
    }
}

/// The tree is gone through with the keys, as the project's: ↓ from the search reaches the
/// rows, ↓ ↑ move, → opens a language, the template reached is chosen.
#[test]
fn the_tree_is_gone_through_with_the_keys() {
    use ui_components::{KeyReach, TextEditing, ViewerKey};
    let store = Arc::new(FakeStore::default());
    let one = |abbreviation: &str, language: &str| {
        format!(
            "[[template]]\nabbreviations = [\"{abbreviation}\"]\nlanguages = [\"{language}\"]\nbody = \"x\"\n"
        )
    };
    let text = one("ff", "css") + &one("cl", "javascript");
    store.global.locked().push(("mixed.toml".into(), text));
    let (mut view, _) = manager(&store);
    let chosen = |view: &ManagerView| view.draft().unwrap().data.abbreviations[0].clone();
    assert_eq!(chosen(&view), "ff");
    view.with_controls(|c, parts| c.focus(parts, Some(SEARCH)));
    let key = |view: &mut ManagerView, key| view.edit_key_with(key, KeyReach::default());
    assert!(key(&mut view, ViewerKey::Down), "from the search to the rows");
    assert_eq!(view.controls.focused(), Some(ROWS));
    assert!(view.list.list().cursor().keyed());
    assert!(key(&mut view, ViewerKey::Down), "to javascript's row");
    assert!(key(&mut view, ViewerKey::Right), "opened");
    assert!(key(&mut view, ViewerKey::Down), "its template");
    assert_eq!(chosen(&view), "cl");
    assert!(key(&mut view, ViewerKey::Up));
    assert!(key(&mut view, ViewerKey::Up), "back to css's template");
    assert_eq!(chosen(&view), "ff");
}

/// The languages are chosen in a list of those the loaded languages tell of (a language
/// living in another's files left out), several at once, the first one ticked staying first.
#[test]
fn a_template_s_languages_are_chosen_among_the_loaded_ones() {
    use code_intelligence::templates::TemplateLanguage;
    let store = Arc::new(FakeStore::default());
    store.global.locked().push(file("log", "x"));
    let manual = Arc::new(Manual::new());
    let runner: Arc<dyn kernel::work::Runner> = manual.clone();
    let state = Arc::new(State::default());
    let language =
        |language, sample, parents| TemplateLanguage { language, sample, contexts: &[], parents };
    state.use_languages(vec![
        language("php", "index.php", &[]),
        language("php_only", "index.php", &["php"]),
        language("blade", "page.blade.php", &["php"]),
        language("css", "style.css", &[]),
    ]);
    let mut view = ManagerView::with_store((store, state), (true, runner));
    settle(&mut view, &manual);
    let named = view.draft().unwrap().data.languages.clone();
    let choices = view.language_choices(&view.draft().unwrap().data);
    let told = ["blade", "css", "php"].map(str::to_owned);
    let unknown = named.iter().filter(|l| !told.contains(l)).cloned();
    let expected: Vec<String> = told.iter().cloned().chain(unknown).collect();
    assert_eq!(choices, expected, "PHP's code in a Blade file isn't offered");
    // The clock stopped as it opens: still appearing when drawn, however busy the machine.
    let clock = kernel::time::TestClock::stopped();
    view.open_languages();
    assert!(view.languages.is_open());
    // Drawn while it appears, the list asks for its own frames (else it's drawn half until the
    // mouse moves): the view doesn't ask for it.
    let wish = {
        let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
        let mut text = text_layout::TextSystem::new();
        let mut scene = render_api::Scene::default();
        ui_components::Viewer::paint(
            &mut view,
            ui_components::ViewerPaint {
                bounds: kernel::Rect::new((0.0, 0.0), (1000.0, 700.0)),
                scale: 1.0,
                text: &mut text,
                scene: &mut scene,
                palette: &palette,
                icons: &icons,
                focused: true,
                waker: None,
            },
        );
        scene.frame_wish()
    };
    drop(clock);
    assert!(wish.wished().any(|(by, _)| by == "picker"), "the list asks while it appears");
    assert_eq!(view.controls.focused(), Some(LANGUAGES), "the list has the keys");
    for language in ["php", "css"] {
        view.toggle_language(language.to_owned());
    }
    settle(&mut view, &manual);
    let now = &view.draft().unwrap().data.languages;
    assert!(now.ends_with(&["php".to_owned(), "css".to_owned()]), "{now:?}");
}

/// The tab focused with no part chosen: the arrows go through the rows without a click.
#[test]
fn the_rows_have_the_keys_when_no_part_does() {
    use ui_components::{KeyReach, TextEditing, ViewerKey};
    let store = Arc::new(FakeStore::default());
    store.global.locked().push(file("aa", "x"));
    store.global.locked().push(file("bb", "y"));
    let (mut view, _) = manager(&store);
    view.with_controls(|c, parts| c.focus(parts, None));
    assert!(view.wants_text(), "the keys are asked for");
    let first = view.draft().unwrap().data.abbreviations[0].clone();
    assert!(view.edit_key_with(ViewerKey::Down, KeyReach::default()));
    assert_eq!(view.controls.focused(), Some(ROWS));
    assert_ne!(view.draft().unwrap().data.abbreviations[0], first, "moved without a click");
}

/// A tab too narrow for the list's least width and the form's: the list takes a share of it,
/// the form what's left (never a negative width), no preview.
#[test]
fn a_narrow_tab_keeps_room_for_the_form() {
    let store = Arc::new(FakeStore::default());
    let (view, _) = manager(&store);
    let palette = ui_components::Palette::dark();
    let ds = ui_components::ds::Ctx::new(&palette, 1.0);
    for width in [120.0, 250.0, 500.0, 1400.0] {
        let (list, preview) = view.columns(Rect::new((0.0, 0.0), (width, 600.0)), &ds);
        assert!(list > 0.0 && list + preview < width, "{width}: {list} + {preview}");
    }
}

/// A new template, not saved yet, has no row: the keys going to the rows keep it chosen.
#[test]
fn a_new_template_stays_when_the_rows_take_the_keys() {
    use ui_components::{KeyReach, TextEditing, ViewerKey};
    let store = Arc::new(FakeStore::default());
    store.global.locked().push(file("aa", "x"));
    let (mut view, _) = manager(&store);
    view.new_holding((String::new(), None));
    assert!(view.draft().unwrap().data.abbreviations.iter().all(|a| a != "aa"));
    view.with_controls(|c, parts| c.focus(parts, None));
    view.edit_key_with(ViewerKey::Down, KeyReach::default());
    let abbreviations = &view.draft().unwrap().data.abbreviations;
    assert!(abbreviations.iter().all(|a| a != "aa"), "still the new one: {abbreviations:?}");
}

/// A language named in another case (`PHP`) is the loaded one (`php`): ticked, not listed
/// twice, and taken off by its row.
#[test]
fn a_language_s_case_doesn_t_make_it_another() {
    use code_intelligence::templates::TemplateLanguage;
    let store = Arc::new(FakeStore::default());
    let text = "[[template]]\nabbreviations = [\"log\"]\nlanguages = [\"PHP\"]\nbody = \"x\"";
    store.global.locked().push(("log.toml".into(), text.into()));
    let manual = Arc::new(Manual::new());
    let runner: Arc<dyn kernel::work::Runner> = manual.clone();
    let state = Arc::new(State::default());
    state.use_languages(vec![TemplateLanguage {
        language: "php",
        sample: "index.php",
        contexts: &[],
        parents: &[],
    }]);
    let mut view = ManagerView::with_store((store, state), (true, runner));
    settle(&mut view, &manual);
    let choices = view.language_choices(&view.draft().unwrap().data);
    assert_eq!(choices, ["php".to_owned()], "listed once");
    view.toggle_language("php".to_owned());
    settle(&mut view, &manual);
    assert!(view.draft().unwrap().data.languages.is_empty(), "taken off");
}

/// "Export…" on a place's folder: every template under it, written to the file picked.
#[test]
fn a_folder_s_templates_are_exported_to_the_file_picked() {
    use ui_components::{AppRequest, Viewer};
    let store = Arc::new(FakeStore::default());
    store.global.locked().push(file("aa", "x"));
    store.global.locked().push(file("bb", "y"));
    let (mut view, manual) = manager(&store);
    let rows = view.exchange_menu(&RowKey::Place(Scope::Global));
    let ids: Vec<&str> = rows
        .iter()
        .filter_map(|r| match r {
            ui_components::ViewMenuEntry::Item { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(ids, [exchange::EXPORT, exchange::IMPORT_HERE]);
    assert!(view.command(exchange::EXPORT));
    let asked = view.take_action();
    assert!(matches!(asked, Some(ViewerAction::Request(AppRequest::PickSavePath { .. }))));
    assert!(view.command("picked-save:/shared/templates.toml"));
    settle(&mut view, &manual);
    let given = store.given.locked().clone();
    assert_eq!(given.len(), 1);
    assert_eq!(code_intelligence::templates::read(&given[0].1).unwrap().len(), 2);
    assert_eq!(view.take_notifications().len(), 1, "told how it went");
}

/// An import whose template answers an abbreviation already there: asked in the form's
/// place; ↵ keeps both.
#[test]
fn an_import_s_clash_is_asked_and_both_kept() {
    use ui_components::{KeyReach, TextEditing, Viewer, ViewerKey};
    let store = Arc::new(FakeStore::default());
    store.global.locked().push(file("aa", "mine"));
    let path = std::path::PathBuf::from("/given/aa.toml");
    store.given.locked().push((path, file("aa", "theirs").1));
    let (mut view, manual) = manager(&store);
    view.import_asked();
    assert!(view.take_action().is_some(), "the file picker asked");
    assert!(view.command("picked-file:/given/aa.toml"));
    settle(&mut view, &manual);
    assert!(view.asking().is_some(), "the question asked");
    assert!(view.edit_key_with(ViewerKey::Enter, KeyReach::default()));
    settle(&mut view, &manual);
    assert!(view.asking().is_none());
    let names: Vec<String> = store
        .global
        .locked()
        .iter()
        .flat_map(|(_, text)| code_intelligence::templates::read(text).unwrap())
        .map(|t| t.abbreviations[0].clone())
        .collect();
    assert_eq!(names, ["aa", "aa2"]);
    assert_eq!(view.take_notifications().len(), 1);
}

/// A templates' file dropped on the tab is imported; another kind, or several, aren't taken.
#[test]
fn a_templates_file_dropped_on_the_tab_is_imported() {
    use ui_components::Viewer;
    let store = Arc::new(FakeStore::default());
    let path = std::path::PathBuf::from("/given/more.toml");
    store.given.locked().push((path.clone(), file("zz", "x").1));
    let (mut view, manual) = manager(&store);
    assert!(view.takes_files(std::slice::from_ref(&path)).is_some());
    assert!(view.takes_files(&["/a/notes.md".into()]).is_none(), "not its kind");
    assert!(view.takes_files(&[path.clone(), path.clone()]).is_none(), "one at a time");
    view.files_dropped(vec![path]);
    settle(&mut view, &manual);
    assert_eq!(store.global.locked().len(), 1, "brought in");
}
