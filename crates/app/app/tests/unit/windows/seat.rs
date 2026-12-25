use super::super::fake;
use super::*;

fn seat(id: u64, within: &Arc<dyn Window>, common: &Common) -> SeatWindow {
    SeatWindow::new(WindowId(id), Arc::clone(within), common.clone())
}

/// Off screen nothing of a project reaches the window it shares; its title is there once
/// it's shown.
#[test]
fn a_project_off_screen_leaves_its_window_alone() {
    let (window, told) = fake::window(100);
    let seat = seat(1, &window, &Common::default());
    seat.set_title("shop");
    seat.request_redraw();
    assert_eq!(*told.title.locked(), "", "not on screen");
    assert_eq!(told.redraws.load(Ordering::SeqCst), 0);
    seat.set_shown(true);
    assert_eq!(*told.title.locked(), "shop");
    seat.request_redraw();
    assert_eq!(told.redraws.load(Ordering::SeqCst), 1);
    assert_eq!(seat.id(), WindowId(1), "its own identity, not the window's");
}

/// What a worker took before the project moved wakes the window it's in by then.
#[test]
fn a_waker_follows_its_project_to_another_window() {
    let (first, first_told) = fake::window(100);
    let (second, second_told) = fake::window(200);
    let seat = seat(1, &first, &Common::default());
    let wake = seat.waker();
    wake();
    assert_eq!(first_told.wakes.load(Ordering::SeqCst), 1);
    assert!(seat.take_woken());
    assert!(!seat.take_woken(), "told once");
    seat.move_to(second);
    wake();
    assert_eq!(first_told.wakes.load(Ordering::SeqCst), 1, "the old one left alone");
    assert_eq!(second_told.wakes.load(Ordering::SeqCst), 1);
    assert!(seat.take_woken());
}

/// A project brought in front is asked of the windows: they know where it sits.
#[test]
fn bringing_a_project_in_front_is_asked_of_the_windows() {
    let (window, told) = fake::window(100);
    let common = Common::default();
    let seat = seat(1, &window, &common);
    seat.focus_window(WindowId(2));
    assert_eq!(*common.asks.locked(), vec![SeatAsk::Show(WindowId(2))]);
    assert!(told.focused.locked().is_empty());
    assert_eq!(told.wakes.load(Ordering::SeqCst), 1, "looked at soon");
}
