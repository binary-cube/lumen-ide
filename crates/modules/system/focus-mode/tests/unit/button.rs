use super::*;

#[test]
fn lit_while_on() {
    let state = Arc::new(FocusState::default());
    let button = FocusButton(Arc::clone(&state));
    assert!(!button.active());
    state.set(true);
    assert!(button.active());
    assert_eq!(button.toggle_command(), Some(crate::TOGGLE.0));
}
