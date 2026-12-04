use super::*;

#[test]
fn off_at_start_then_toggled() {
    let state = FocusState::default();
    assert!(!state.is_on());
    assert!(state.toggle() && state.is_on());
    assert!(!state.toggle() && !state.is_on());
    state.set(true);
    assert!(state.is_on());
}
