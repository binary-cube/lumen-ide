//! The environments' tab: read from the files on a worker, typed in, written back to them.

use super::*;
use std::time::Duration;
use ui_components::Pointing;
use ui_components::TextEditing;

fn wait(view: &mut EnvView, ready: impl Fn(&EnvView) -> bool) {
    kernel::eventually::until(Duration::from_secs(10), || {
        if ready(view) {
            return true;
        }
        view.poll();
        false
    });
}

/// The form's change written now, waited for.
fn write_now(view: &mut EnvView) {
    view.save();
    view.tell(EnvMessage::SaveNow);
    wait(view, |v| !v.files.model().unsaved());
}

#[test]
fn a_variable_typed_is_written_to_its_file() {
    let dir = std::env::temp_dir().join(format!("http-envview-{:x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(http_requests::env::PUBLIC), r#"{"dev": {"host": "e.com"}}"#).unwrap();
    let mut view = EnvView::default();
    view.set_data(&EnvData { file: dir.join("api.http"), root: Some(dir.clone()) });
    wait(&mut view, |v| v.files.model().folder.get().is_some());
    assert_eq!(view.names, ["dev"]);
    assert_eq!(view.lines[0].len(), 2, "host and an empty row");
    // A new private variable.
    view.focus = Some((1, false));
    view.text_input("token");
    view.focus = Some((1, true));
    view.text_input("t0k");
    view.lines[0][1].private = true;
    write_now(&mut view);
    let private = std::fs::read_to_string(dir.join(http_requests::env::PRIVATE)).unwrap();
    assert!(private.contains("\"token\": \"t0k\""), "{private}");
    let public = std::fs::read_to_string(dir.join(http_requests::env::PUBLIC)).unwrap();
    assert!(public.contains("e.com") && !public.contains("t0k"), "{public}");
    // The cell typed in: its selection copied; a private value isn't.
    view.focus = Some((1, false));
    view.select_all();
    assert_eq!(view.selected_text().as_deref(), Some("token"));
    view.focus = Some((1, true));
    view.select_all();
    assert_eq!(view.selected_text(), None);
    kernel::scratch::remove_all(&dir);
}

#[test]
fn an_environment_is_renamed_on_its_tab_and_deleted_once_confirmed() {
    let dir = std::env::temp_dir().join(format!("http-envview-{:x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(&dir).unwrap();
    let public = r#"{"$shared": {"v": "1"}, "dev": {"host": "e.com", "SSLConfiguration": {"verifyHostCertificate": false}}, "prod": {"host": "p.com"}}"#;
    std::fs::write(dir.join(http_requests::env::PUBLIC), public).unwrap();
    std::fs::write(dir.join(http_requests::env::PRIVATE), r#"{"dev": {"token": "t"}}"#).unwrap();
    let mut view = EnvView::default();
    view.set_data(&EnvData { file: dir.join("api.http"), root: Some(dir.clone()) });
    wait(&mut view, |v| v.files.model().folder.get().is_some());
    assert_eq!(view.names, ["$shared", "dev", "prod"]);
    // `$shared` keeps its name; a name taken isn't one.
    view.start_rename(0);
    assert!(view.renaming.is_none());
    view.start_rename(1);
    view.text_input("prod");
    view.edit_key_with(ViewerKey::Enter, KeyReach::default());
    assert!(view.renaming.is_some() && view.error.is_some(), "taken: it stays typed");
    view.select_all();
    assert_eq!(view.selected_text(), None, "the name being typed isn't copied out");
    view.text_input("staging");
    view.edit_key_with(ViewerKey::Enter, KeyReach::default());
    assert_eq!(view.names, ["$shared", "staging", "prod"]);
    write_now(&mut view);
    let written = std::fs::read_to_string(dir.join(http_requests::env::PUBLIC)).unwrap();
    assert!(written.contains("verifyHostCertificate") && !written.contains("\"dev\""));
    let private = std::fs::read_to_string(dir.join(http_requests::env::PRIVATE)).unwrap();
    assert!(private.contains("staging"), "{private}");
    // Renamed again after the write: the settings still follow it.
    view.start_rename(1);
    view.text_input("stage");
    view.edit_key_with(ViewerKey::Enter, KeyReach::default());
    write_now(&mut view);
    let written = std::fs::read_to_string(dir.join(http_requests::env::PUBLIC)).unwrap();
    assert!(written.contains("verifyHostCertificate"), "{written}");
    // Deleted: asked first (nothing gone yet), gone once the answer is yes.
    view.menu_tab = Some(2);
    assert!(view.command("env-delete"));
    assert!(matches!(view.take_action(), Some(ViewerAction::WithHost(_))));
    assert_eq!(view.names.len(), 3, "not before the answer");
    view.files.send(EnvMessage::Delete("prod".into()));
    view.files.drain();
    view.poll();
    assert_eq!(view.names, ["$shared", "stage"]);
    kernel::scratch::remove_all(&dir);
}

#[test]
fn the_row_tab_moves_to_is_scrolled_into_view() {
    // As last drawn: rows of 34 points, 5 of them showing.
    let mut view = EnvView {
        names: vec!["dev".into()],
        lines: vec![(0..20).map(|_| Line::empty()).collect()],
        row_px: 34.0,
        visible_rows: 5,
        ..EnvView::default()
    };
    view.focus = Some((4, true));
    view.edit_key_with(ViewerKey::Tab, KeyReach::default());
    assert_eq!(view.focus, Some((5, false)));
    assert_eq!(view.scroll, 34.0, "one row down: the sixth shows at the bottom");
    view.focus = Some((0, false));
    view.keep_visible(0);
    assert_eq!(view.scroll, 0.0, "back up to the first");
}

/// Its parts take the input: a cell pressed has the keys (a text cursor over it); while a
/// name is typed on a tab, the name keeps them, a cell pressed meanwhile or not.
#[test]
fn the_keys_go_to_the_name_being_typed_else_to_the_cell_pressed() {
    let mut view = EnvView {
        names: vec!["$shared".into(), "dev".into()],
        lines: vec![vec![Line::empty()], vec![Line::empty()]],
        tab: 1,
        ..EnvView::default()
    };
    view.hits = vec![
        (Rect::new((0.0, 0.0), (80.0, 30.0)), Hit::Tab(1)),
        (Rect::new((0.0, 100.0), (100.0, 30.0)), Hit::Cell(0, false)),
    ];
    let on_cell = Point::new(10.0, 110.0);
    view.hover(on_cell);
    assert_eq!(view.cursor_at(on_cell), Some(ViewerCursor::Text));
    view.hover(Point::new(10.0, 10.0));
    assert_eq!(view.cursor_at(Point::new(10.0, 10.0)), Some(ViewerCursor::Pointer), "a tab");
    view.pointer_down(on_cell, 1, ui_components::PressMods::default());
    assert_eq!(view.focus, Some((0, false)));
    assert!(view.text_input("host"));
    assert_eq!(view.lines[1][0].name.text(), "host");
    assert_eq!(view.lines[1].len(), 2, "the last row typed in: an empty one after it");
    view.start_rename(1);
    view.pointer_down(on_cell, 1, ui_components::PressMods::default());
    assert!(view.text_input("qa"));
    assert_eq!(view.renaming.as_ref().map(|(_, i)| i.text()), Some("qa"));
    assert_eq!(view.lines[1][0].name.text(), "host", "the cell pressed didn't take them");
    assert!(view.edit_key_with(ViewerKey::Tab, KeyReach::default()), "⇥ takes the name");
    assert_eq!(view.names[1], "qa");
    assert!(view.text_input("!"), "the cell has them again");
    assert!(view.lines[1][0].name.text().contains('!'));
}

/// Many variables show the shared scrollbar at the view's right: its thumb pressed and
/// dragged down scrolls the rows (by whole rows, as drawn), let go it ends; the wheel
/// scrolls too.
#[test]
fn many_rows_scroll_by_their_thumb() {
    let mut view = EnvView {
        names: vec!["dev".into()],
        lines: vec![(0..40).map(|_| Line::empty()).collect()],
        ..EnvView::default()
    };
    let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
    let mut text = text_layout::TextSystem::new();
    let mut paint = |view: &mut EnvView| {
        let mut scene = render_api::Scene::default();
        view.paint(ViewerPaint {
            bounds: Rect::new((0.0, 0.0), (600.0, 400.0)),
            scale: 1.0,
            text: &mut text,
            scene: &mut scene,
            palette: &palette,
            icons: &icons,
            focused: true,
            waker: None,
        });
    };
    paint(&mut view);
    assert!(view.scroll(0.0, 40.0), "the wheel");
    view.scroll = 0.0;
    paint(&mut view);
    let thumb = Point::new(596.0, 100.0);
    view.pointer_down(thumb, 1, ui_components::PressMods::default());
    assert!(view.drag(Point::new(596.0, 220.0)));
    assert!(view.scroll > 0.0, "dragged down: scrolled");
    assert!(view.release());
    assert_eq!(view.focus, None, "no cell pressed");
}

/// An environment's tab: its menu is on that environment (plan 108).
#[test]
fn an_environments_menu_is_on_it() {
    let mut view = EnvView { names: vec!["dev".into(), "prod".into()], ..EnvView::default() };
    assert!(view.menu_targets().is_empty());
    view.menu_tab = Some(1);
    let on = view.menu_targets();
    assert_eq!((on[0].kind, on[0].id.as_deref()), (crate::targets::ENVIRONMENT, Some("prod")));
}
