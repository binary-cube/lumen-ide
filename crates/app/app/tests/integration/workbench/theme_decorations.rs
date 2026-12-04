//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// Over minutes: idle (by design) they stand still; the window unfocused, hidden, covered
/// by Relax mode (started by itself while unfocused) — and back in front, they move again
/// at once, their clock going on, without any other input.
#[test]
fn they_move_again_whenever_the_window_comes_back() {
    let (mut wb, mut text, mut scene) = window("matrix");
    let start = Instant::now();
    wb.decorations_input(start);
    let pause = wb.chrome.decorations.idle.unwrap_or(Duration::from_secs(20));
    assert!(wb.decorations_deadline(start).is_some());
    // Minutes without input: still (by design).
    let later = start + pause + Duration::from_secs(120);
    assert_eq!(wb.decorations_deadline(later), None);
    // Unfocused, then hidden, then back and focused: moving again, no input needed.
    wb.set_decorations_window(false, true, false);
    wb.set_decorations_window(false, false, false);
    let back = later + Duration::from_secs(300);
    wb.set_decorations_window(true, true, false);
    assert_eq!(wb.decorations_deadline(back), None, "still waiting for the window to return");
    wb.window_returned(back, true);
    assert!(wb.decorations_deadline(back).is_some(), "back in front: they move");
    // Relax mode started by itself in the unfocused window, closed once back: moving again.
    // Its settings are the process's (another test's window would set them back).
    let _alone = crate::modules::hold_process();
    let relax = relax::settings::config();
    relax::settings::set_config(relax::settings::Config {
        idle_minutes: Some(5),
        ..relax::settings::Config::DEFAULT
    });
    wb.set_decorations_window(false, true, false);
    let idle = back + Duration::from_secs(301);
    assert!(wb.run_idle_actions(idle, true), "started unfocused");
    relax::settings::set_config(relax);
    scene.reset(Rgba::BLACK);
    wb.paint(&mut text, &mut scene);
    assert!(!wb.decorations_drawn());
    wb.set_decorations_window(true, true, false);
    wb.window_returned(idle + Duration::from_secs(60), true);
    wb.edit_key(&mut text, EditKey::Escape);
    let after = idle + Duration::from_secs(61);
    wb.decorations_input(after);
    scene.reset(Rgba::BLACK);
    let before = wb.chrome.decorations.clock.time();
    wb.paint(&mut text, &mut scene);
    assert!(wb.decorations_drawn(), "drawn again");
    assert!(wb.decorations_deadline(Instant::now()).is_some(), "asking frames again");
    std::thread::sleep(Duration::from_millis(30));
    scene.reset(Rgba::BLACK);
    wb.paint(&mut text, &mut scene);
    assert!(wb.chrome.decorations.clock.time() > before, "their clock goes on");
}

/// A view drawing the whole window (Relax mode) suspends them: not drawn, no frame of
/// only them, none asked, their clock stopped; once it closes they're back from where they
/// were.
#[test]
fn a_view_covering_the_window_suspends_them_until_it_closes() {
    for id in ["christmas-dark", "matrix"] {
        let (mut wb, mut text, mut scene) = window(id);
        assert!(wb.decorations_drawn(), "{id}");
        let now = Instant::now();
        wb.decorations_input(now);
        assert!(wb.decorations_deadline(now).is_some());
        assert_eq!(wb.run_command(command_model::CommandId("relax.start")), Some(true));
        scene.reset(Rgba::BLACK);
        wb.paint(&mut text, &mut scene);
        let time = wb.chrome.decorations.clock.time();
        assert!(!wb.decorations_drawn(), "{id}: not in the scene");
        assert!(!wb.repaint_decorations(&mut scene), "{id}: no frame of only them");
        assert_eq!(wb.decorations_deadline(Instant::now()), None, "{id}: no frames asked");
        std::thread::sleep(Duration::from_millis(60));
        wb.paint(&mut text, &mut scene);
        assert_eq!(wb.chrome.decorations.clock.time(), time, "{id}: their clock stopped");
        wb.edit_key(&mut text, EditKey::Escape);
        assert!(!wb.has_modal_view());
        scene.reset(Rgba::BLACK);
        wb.paint(&mut text, &mut scene);
        assert!(wb.decorations_drawn(), "{id}: back");
        assert!(wb.decorations_deadline(Instant::now()).is_some(), "{id}: moving again");
        assert!(wb.chrome.decorations.clock.time() - time < 0.05, "{id}: from where they were");
    }
}
