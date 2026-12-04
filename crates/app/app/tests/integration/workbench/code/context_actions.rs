//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// The cursor moved, then another kind of tab came to the front before the bulb was worked
/// out: nothing stays due — a wait left due asked for a frame at every frame (the app at
/// 100% of a core, idle).
#[test]
fn a_tab_of_another_kind_in_front_leaves_no_wait_due() {
    let (mut wb, mut text, _) = opened("other-tab");
    let clock = kernel::time::TestClock::stopped();
    cursor(&mut wb, "Cart()");
    frame(&mut wb, &mut text);
    assert!(wb.data.actions.due.is_some(), "the bulb waits for the cursor to rest");
    assert_eq!(wb.run_command(task_manager::OPEN), Some(true));
    clock.advance(code::context_actions::BULB_DELAY);
    frame(&mut wb, &mut text);
    let now = kernel::time::now();
    assert!(
        wb.served_deadline().is_none_or(|at| at > now),
        "nothing due once the editor isn't in front"
    );
}
