use super::*;

/// While work runs the hold is taken, once it ends it's let go; always: at once; off: none.
#[test]
fn the_hold_follows_the_mode_and_the_work() {
    let keeper = crate::keeper::keeper();
    follow(Mode::WhileWorking).unwrap();
    assert!(!keeper.is_held(), "nothing runs yet");
    step(Mode::WhileWorking, true);
    assert!(keeper.is_held(), "work runs: kept awake");
    step(Mode::WhileWorking, true);
    assert!(keeper.is_held());
    step(Mode::WhileWorking, false);
    assert!(!keeper.is_held(), "the work ended: it may sleep");
    follow(Mode::Always).unwrap();
    assert!(keeper.is_held());
    follow(Mode::Off).unwrap();
    assert!(!keeper.is_held());
}

/// A look of an older mode (a tick already given to the pool when the mode changed) does
/// nothing; one of the current mode takes the hold while work runs.
#[test]
fn a_look_of_an_older_mode_does_nothing() {
    let keeper = crate::keeper::keeper();
    follow(Mode::Off).unwrap();
    // The generation now (other tests may move it: read right before the looks).
    let current = GENERATION.load(Ordering::Acquire);
    look(current.wrapping_sub(1), Mode::WhileWorking, &|| true);
    assert!(!keeper.is_held(), "an older mode's look never acts");
    look(current, Mode::WhileWorking, &|| true);
    let moved = GENERATION.load(Ordering::Acquire) != current;
    assert!(keeper.is_held() || moved, "the current mode's look takes the hold");
    follow(Mode::Off).unwrap();
}
