use super::*;

/// The levels nobody waits for get the lower classes; the others keep the default.
#[test]
fn only_the_work_nobody_waits_for_is_lowered() {
    assert_eq!(class_of(Priority::Now), Class::Default);
    assert_eq!(class_of(Priority::Soon), Class::Default);
    assert_eq!(class_of(Priority::Normal), Class::Default);
    assert_eq!(class_of(Priority::Background), Class::Utility);
    assert_eq!(class_of(Priority::Idle), Class::Background);
}

/// A thread follows its job's class and back (on a thread of the test's own: the class
/// stays with it).
#[test]
fn a_thread_follows_its_job_s_class() {
    let seen = std::thread::spawn(|| {
        follow(Priority::Idle);
        let lowered = CURRENT.with(Cell::get);
        follow(Priority::Soon);
        (lowered, CURRENT.with(Cell::get))
    })
    .join()
    .unwrap();
    let lowered_where_supported =
        if cfg!(any(target_os = "macos", windows)) { Class::Background } else { Class::Default };
    assert_eq!(seen, (lowered_where_supported, Class::Default));
}
