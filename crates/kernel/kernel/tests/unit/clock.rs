use super::*;

#[test]
fn now_is_after_the_epoch_and_moves_forward() {
    let first = unix_now();
    // 2020-01-01: a clock that works is past it.
    assert!(first > 1_577_836_800, "{first}");
    assert!(unix_now() >= first);
}
