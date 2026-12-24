use super::*;

fn double(n: &u32) -> u32 {
    n * 2
}

#[test]
fn without_a_window_a_question_is_answered_at_once_and_kept() {
    let mut asked: Asked<u32, u32> = Asked::new("test-asked", 2);
    assert_eq!(asked.get(&1), None);
    asked.ask(1, double);
    assert_eq!(asked.get(&1), Some(&2));
    asked.ask(2, double);
    asked.ask(3, double);
    assert_eq!(asked.get(&1), None, "the oldest let go");
    assert_eq!(asked.get(&3), Some(&6));
}

#[test]
fn with_a_window_the_answer_comes_back_at_a_poll() {
    let mut asked: Asked<u32, u32> = Asked::new("test-asked", 8);
    let wake: Wake = std::sync::Arc::new(|| {});
    asked.set_wake(&Some(wake));
    asked.ask(4, double);
    assert_eq!(asked.get(&4), None, "not on the asking thread");
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(5))
        .saying(|| "the worker's answer".into())
        .surely(|| asked.poll());
    assert_eq!(asked.get(&4), Some(&8));
}
