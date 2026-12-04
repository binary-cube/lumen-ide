//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// A load made again after the one before it stopped holds what a new one holds, and what
/// its modules keep for the whole process is back (Zig's folders).
#[test]
fn a_load_made_again_holds_what_a_new_one_holds() {
    if !alone("reload::tests::a_load_made_again_holds_what_a_new_one_holds") {
        return;
    }
    let (first, _) = load();
    let wanted = shape(&first);
    first.manager.stop();
    assert!(!kernel::paths::owners().contains(&"lang.zig"));
    let (again, _) = load();
    assert_eq!(shape(&again), wanted, "the same windows, languages, viewers, modules");
    assert!(kernel::paths::owners().contains(&"lang.zig"), "its folders back");
}
