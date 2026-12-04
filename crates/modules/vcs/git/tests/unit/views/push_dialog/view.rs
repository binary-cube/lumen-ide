use super::*;
use crate::fake::FakeRepository;
use ui_components::InTab;
use ui_components::ModalView;
use ui_components::Pointing;
use ui_components::Selecting;
use ui_components::TextEditing as _;
use version_control::Remote;

fn dialog() -> PushDialog {
    let mut d = PushDialog::default();
    d.set_data(&PushRequest {
        repo: Arc::new(FakeRepository::default()),
        remotes: vec![Remote { name: "origin".into(), url: "git@host:a.git".into() }],
        branches: vec!["main".into()],
        states: Vec::new(),
        branch: Some("main".into()),
        remote: None,
    });
    d
}

/// Its button sends it and closes; no key does (a push is the user's to choose).
#[test]
fn its_button_sends_it_and_no_key_does() {
    let mut d = dialog();
    assert!(!d.edit_key(ViewerKey::Enter), "Enter pushes nothing");
    assert!(!d.closed() && d.take_action().is_none());
    assert!(d.command(GO));
    assert!(d.closed());
    assert!(matches!(d.take_action(), Some(ViewerAction::WithHost(_))));
}

/// The footer's buttons: Push (in the accent, no `↵` on it), Cancel.
#[test]
fn its_buttons_are_in_the_footer_push_without_a_key() {
    let mut d = dialog();
    let buttons = d.modal_buttons();
    assert_eq!(buttons.iter().map(|b| b.id).collect::<Vec<_>>(), [GO, CANCEL]);
    assert!(buttons[0].main && buttons[0].keyless && buttons[0].enabled);
    d.form.as_mut().unwrap().lines[0].push = false;
    assert!(!d.modal_buttons()[0].enabled, "nothing chosen: not pressed");
    assert!(d.command(CANCEL));
    assert!(matches!(d.take_action(), Some(ViewerAction::Close)));
}

#[test]
fn a_force_push_is_confirmed_first() {
    let mut d = dialog();
    d.form.as_mut().unwrap().force = true;
    d.command(GO);
    assert!(d.confirming && !d.closed() && d.take_action().is_none());
    assert!(d.modal_buttons()[0].danger, "asked again in the danger color");
    d.command(GO);
    assert!(d.closed());
}

#[test]
fn a_change_after_asking_asks_again() {
    let mut d = dialog();
    d.form.as_mut().unwrap().force = true;
    d.command(GO);
    d.apply(Hit::Tags);
    assert!(!d.confirming);
}

#[test]
fn nothing_goes_with_nothing_chosen() {
    let mut d = dialog();
    d.form.as_mut().unwrap().lines[0].push = false;
    d.command(GO);
    assert!(!d.closed());
}

/// Opened with the current branch far down the list: the rows start so it's in sight.
#[test]
fn the_branch_pushed_is_in_sight_when_it_opens() {
    let mut d = PushDialog::default();
    let branches: Vec<String> = (0..20).map(|i| format!("feature/{i:02}")).collect();
    d.set_data(&PushRequest {
        repo: Arc::new(FakeRepository::default()),
        remotes: vec![Remote { name: "origin".into(), url: "git@host:a.git".into() }],
        branches,
        states: Vec::new(),
        branch: Some("feature/15".into()),
        remote: None,
    });
    let at = d.form.as_ref().unwrap().lines.iter().position(|l| l.push).unwrap();
    assert!((d.first..d.first + ROWS_SHOWN).contains(&at), "{at} in sight from {}", d.first);
}

#[test]
fn tab_keeps_the_row_typed_in_shown() {
    let mut d = dialog();
    d.edit_key(ViewerKey::Tab);
    assert_eq!(d.typing, Some(0));
    assert_eq!(d.first, 0);
}

/// Twenty branches (more than shown, so the table has its scrollbar), painted once.
fn many_branches() -> PushDialog {
    let mut d = PushDialog::default();
    let branches: Vec<String> = (0..20).map(|i| format!("feature/{i:02}")).collect();
    d.set_data(&PushRequest {
        repo: Arc::new(FakeRepository::default()),
        remotes: vec![Remote { name: "origin".into(), url: "git@host:a.git".into() }],
        branches,
        states: Vec::new(),
        branch: Some("feature/00".into()),
        remote: None,
    });
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    let mut text = text_layout::TextSystem::new();
    let bounds = Rect::new((0.0, 0.0), (720.0, 520.0));
    let mut scene = render_api::Scene::default();
    d.paint(ViewerPaint {
        bounds,
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
    d
}

/// Many branches: the app's scrollbar in the margin right of the table; its thumb dragged
/// moves the rows a row at a time (never past the end), ticking nothing.
#[test]
fn the_table_s_thumb_is_dragged_a_row_at_a_time() {
    let mut d = many_branches();
    assert_eq!(d.first, 0);
    let ticked = |d: &PushDialog| d.form.as_ref().unwrap().lines.iter().filter(|l| l.push).count();
    let before = ticked(&d);
    let (lane, _) = d.bar_area.expect("a scrollbar: more branches than shown");
    let y = lane.min_y() + 6.0;
    let x = (0..16)
        .map(|dx| lane.max_x() - 1.0 - dx as f32)
        .find(|x| {
            Viewer::press(&mut d, Point::new(*x, y), 1);
            d.bar.is_dragging()
        })
        .expect("the thumb at the table's top");
    assert!(d.drag(Point::new(x, y + 90.0)) && d.first > 0);
    d.drag(Point::new(x, y + 10_000.0));
    assert_eq!(d.first, 20 - ROWS_SHOWN, "at its end, no further");
    assert!(d.release());
    assert_eq!(ticked(&d), before, "nothing ticked by it");
}

/// Over the table's thumb the cursor is the scrollbar's own, never a row name's I-beam nor
/// what was hovered before (a name, a box), and it stays the bar's while the thumb is held.
#[test]
fn the_cursor_over_the_table_s_thumb_is_the_scrollbar_s() {
    let mut d = many_branches();
    let (lane, _) = d.bar_area.expect("a scrollbar: more branches than shown");
    let y = lane.min_y() + 6.0;
    let thumb = (0..16)
        .map(|dx| Point::new(lane.max_x() - 1.0 - dx as f32, y))
        .find(|p| d.bar.contains(*p))
        .expect("the thumb at the table's top");
    let at = |d: &PushDialog, hit: Hit| {
        d.hits.iter().find(|(_, h)| *h == hit).map(|(r, _)| r.center()).expect("shown")
    };
    let name = at(&d, Hit::Name(0));
    let tick = at(&d, Hit::Push(0));
    for before in [name, tick, name] {
        d.hover(before);
        assert_ne!(d.cursor_at(before), Some(ui_components::scrollbar::CURSOR));
        d.hover(thumb);
        assert_eq!(d.cursor_at(thumb), Some(ui_components::scrollbar::CURSOR), "after {before:?}");
    }
    Viewer::press(&mut d, thumb, 1);
    assert!(d.bar.is_dragging());
    let below = Point::new(name.x, thumb.y + 40.0);
    d.drag(below);
    assert_eq!(d.cursor_at(below), Some(ui_components::scrollbar::CURSOR), "while dragged");
    d.release();
}

/// A row's name pressed: the keys and the text go to it (through its parts' focus), an
/// edit asks again before a force push; a press on a box takes the keys away from it.
#[test]
fn a_rows_name_takes_the_keys_once_pressed() {
    let mut d = dialog();
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    let mut text = text_layout::TextSystem::new();
    d.paint(ViewerPaint {
        bounds: Rect::new((0.0, 0.0), (720.0, 520.0)),
        scale: 1.0,
        text: &mut text,
        scene: &mut render_api::Scene::default(),
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
    let (field, _) = *d.hits.iter().find(|(_, h)| matches!(h, Hit::Name(0))).unwrap();
    d.form.as_mut().unwrap().force = true;
    d.command(GO);
    assert!(d.confirming);
    Viewer::press(&mut d, Point::new(field.max_x() - 2.0, field.min_y() + 4.0), 1);
    d.release();
    assert_eq!(d.typing, Some(0));
    assert!(!d.confirming, "a press in a name asks again");
    assert!(d.text_input("-x"));
    assert!(d.edit_key(ViewerKey::Backspace));
    assert_eq!(d.form.as_ref().unwrap().lines[0].remote_name.text(), "main-");
    assert!(d.command("select_all"));
    assert_eq!(d.selected_text().as_deref(), Some("main-"));
    // Pasted: its first line, into the row typed in.
    assert!(d.paste("-y\nnext"));
    assert_eq!(d.form.as_ref().unwrap().lines[0].remote_name.text(), "-y");
    let (tags, _) = *d.hits.iter().find(|(_, h)| *h == Hit::Tags).unwrap();
    Viewer::press(&mut d, tags.center(), 1);
    assert!(d.typing.is_none() && !d.text_input("y"), "a box pressed: no name typed in");
    assert!(d.selected_text().is_none(), "no row: nothing to copy");
    d.form.as_mut().unwrap().force = true;
    d.command(GO);
    assert!(!d.paste("z") && !d.confirming, "pasted with nowhere to take it: asked again");
}

/// The remotes' list open: the wheel is its own even where it can't scroll (the rows under
/// it stay).
#[test]
fn the_open_remotes_list_keeps_the_wheel() {
    let mut d = dialog();
    d.open_remotes();
    d.hover(Point::new(5.0, 5.0));
    let first = d.first;
    assert!(Viewer::scroll(&mut d, 0.0, 500.0), "the list's");
    assert_eq!(d.first, first, "the rows didn't move");
}
