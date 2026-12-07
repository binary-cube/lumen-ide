use super::*;
use ui_components::Pointing;
use ui_components::Selecting;
use ui_components::TextEditing as _;
use ui_components::ds::Pen;

/// The rows listed (the model's): the filter keeps those of a date; a click opens one.
#[test]
fn the_recordings_are_filtered_and_one_opened() {
    let rows = vec![
        Listed {
            path: "/p/profile-20261120-140000.json".into(),
            name: "profile-20261120-140000.json".into(),
            when: "2026-11-20 14:00:00".into(),
            size: 2,
        },
        Listed {
            path: "/p/profile-20261119-101500.json".into(),
            name: "profile-20261119-101500.json".into(),
            when: "2026-11-19 10:15:00".into(),
            size: 2,
        },
    ];
    let mut view =
        RecordingsView::new(std::sync::Arc::new(profiling_collect::recordings::LocalRecordings));
    view.store.inbox().send(RecordingsMessage::Listed(rows));
    view.store.drain();
    view.filter.set_text("2026-11-19");
    assert_eq!(view.shown().len(), 1);
    view.drawn = vec![(Rect::new((0.0, 100.0), (400.0, 30.0)), 0)];
    match view.click(Point::new(10.0, 110.0)) {
        Some(ViewerAction::Open(workbench_model::FileOpening { path, .. })) => {
            assert!(path.ends_with("profile-20261119-101500.json"))
        }
        other => panic!("{other:?}"),
    }
}

/// More recordings than the page holds: its scrollbar's thumb pressed and dragged down
/// scrolls it, through the view's own press, drag and release.
#[test]
fn the_page_s_thumb_dragged_scrolls_it() {
    let mut view =
        RecordingsView::new(std::sync::Arc::new(profiling_collect::recordings::LocalRecordings));
    let rows = (0..120)
        .map(|i| Listed {
            path: PathBuf::from(format!("profile-{i}.json")),
            name: format!("profile-{i}.json"),
            when: format!("moment {i}"),
            size: 1024,
        })
        .collect();
    view.store.inbox().send(RecordingsMessage::Listed(rows));
    view.store.drain();
    let icons = icons::Icons::builtin();
    let palette = ui_components::Palette::dark();
    let mut text = text_layout::TextSystem::new();
    let mut scene = render_api::Scene::default();
    let bounds = Rect::new((0.0, 0.0), (900.0, 400.0));
    view.paint(ViewerPaint {
        bounds,
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
    assert!(view.content_h > bounds.size.height, "longer than the page");
    let thumb = Point::new(bounds.max_x() - 4.0, 8.0);
    view.hover(thumb);
    assert!(view.click(thumb).is_none(), "the scrollbar takes the press");
    assert!(view.drag(Point::new(thumb.x, 160.0)), "the thumb moved");
    assert!(view.scroll > 0.0, "dragged down");
    assert!(view.release());
    assert!(!view.drag(Point::new(thumb.x, 300.0)), "let go: the moves don't reach it");
}

/// Paints the filter where the page draws it (a known place for the presses).
fn paint_filter(view: &mut RecordingsView) {
    let palette = ui_components::palette::Palette::dark();
    let ctx = ds::Ctx::new(&palette, 1.0);
    let mut layer = render_api::Layer::default();
    let mut text = text_layout::TextSystem::new();
    let icons = icons::Icons::builtin();
    let focused = view.typing();
    let field = Rect::new((0.0, 0.0), (300.0, 34.0));
    view.filter.paint(
        &mut Pen { layer: &mut layer, text: &mut text, icons: &icons, ds: &ctx },
        (field, focused),
        "",
    );
}

/// The filter is a part: a press on it gives it the keys (typed text goes in, one line, the
/// list back at its top), its × empties it and keeps them; Esc empties it, then gives them
/// up; Tab does nothing; a press elsewhere takes them away.
#[test]
fn the_filter_has_the_keys_after_a_press_on_it() {
    let mut view =
        RecordingsView::new(std::sync::Arc::new(profiling_collect::recordings::LocalRecordings));
    paint_filter(&mut view);
    let on = Point::new(20.0, 10.0);
    assert!(!view.wants_text());
    assert!(!view.text_input("x"), "no part has the keys");
    assert!(view.click(on).is_none());
    assert!(view.wants_text());
    view.hover(on);
    assert_eq!(view.cursor_at(on), Some(ViewerCursor::Text));
    view.scroll = 50.0;
    assert!(view.text_input("20\n26"));
    assert_eq!((view.filter.text(), view.scroll), ("20 26", 0.0), "a line break: a space");
    assert!(view.edit_key_with(ViewerKey::Backspace, KeyReach::default()));
    assert!(view.edit_key_with(ViewerKey::Backspace, KeyReach::default()));
    assert!(view.edit_key_with(ViewerKey::Backspace, KeyReach::default()));
    assert!(view.text_input("2"));
    assert_eq!(view.filter.text(), "202");
    assert!(!view.edit_key_with(ViewerKey::Tab, KeyReach::default()), "Tab isn't its");
    assert!(view.wants_text(), "nor does it move the keys");
    // ⌘A selects it (⌘C copies it), ⌘X cuts it, ⌘Z brings it back.
    assert!(view.command("select_all"));
    assert_eq!(view.selected_text().as_deref(), Some("202"));
    assert!(view.command("cut") && view.filter.text().is_empty());
    assert!(view.command("undo"));
    assert_eq!(view.filter.text(), "202");
    // With text, × shows at its right end (the shared field's room for it): it empties it.
    paint_filter(&mut view);
    let clear = Point::new(300.0 - 17.0, 17.0);
    view.hover(clear);
    assert_eq!(view.cursor_at(clear), Some(ViewerCursor::Pointer), "a hand on ×");
    view.scroll = 50.0;
    assert!(view.click(clear).is_none());
    assert_eq!((view.filter.text(), view.scroll), ("", 0.0), "cleared, from the top");
    assert!(view.wants_text(), "still typing");
    paint_filter(&mut view);
    view.text_input("a");
    assert!(view.edit_key_with(ViewerKey::Escape, KeyReach::default()));
    assert_eq!(view.filter.text(), "");
    assert!(view.wants_text(), "the first Esc empties it");
    assert!(view.edit_key_with(ViewerKey::Escape, KeyReach::default()));
    assert!(!view.wants_text(), "the second gives the keys up");
    view.click(on);
    assert!(view.wants_text());
    view.click(Point::new(20.0, 200.0));
    assert!(!view.wants_text(), "a press elsewhere takes them away");
    assert!(!view.command("select_all"), "⌘A no longer its");
}

/// Its menu is on the recording under the mouse, of the profiler's own kind (plan 108).
#[test]
fn a_rows_menu_is_on_its_recording() {
    use ui_components::Viewer as _;
    let mut view =
        RecordingsView::new(std::sync::Arc::new(profiling_collect::recordings::LocalRecordings));
    assert!(view.menu_targets().is_empty());
    view.menu_on = Some("/profiles/profile-a.json".into());
    let on = view.menu_targets();
    assert_eq!((on[0].kind, on[0].id.as_deref()), (crate::RECORDING, Some("profile-a.json")));
    assert_eq!(view.menu_domain(), Some(crate::TOOL));
}
