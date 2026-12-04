use super::*;

/// The most urgent level goes first; within a level, the first in.
#[test]
fn the_most_urgent_first_then_in_order() {
    let now = Instant::now();
    let mut queues = Queues::default();
    queues.push("idle", Priority::Idle, now);
    queues.push("soon-1", Priority::Soon, now);
    queues.push("now", Priority::Now, now);
    queues.push("soon-2", Priority::Soon, now);
    let order: Vec<_> = std::iter::from_fn(|| queues.next(now).map(|q| q.task)).collect();
    assert_eq!(order, ["now", "soon-1", "soon-2", "idle"]);
}

/// A job that waited long enough climbs: an idle one waiting four steps goes before a fresh
/// one more urgent than where it started.
#[test]
fn a_waiting_job_climbs_so_none_waits_for_ever() {
    let start = Instant::now();
    let mut queues = Queues::default();
    queues.push("idle", Priority::Idle, start);
    let later = start + AGE_STEP * 4;
    queues.push("soon", Priority::Soon, later);
    // Waited 4 steps: Idle (4) counts as Now (0), more urgent than a fresh Soon (1).
    assert_eq!(queues.next(later).map(|q| q.task), Some("idle"));
    assert_eq!(queues.by_level(), [0, 1, 0, 0, 0]);
}

/// A stream of fresh `Now` jobs never holds a waiting one for ever: past `Now`, it goes first.
#[test]
fn fresh_now_jobs_never_hold_a_waiting_one_for_ever() {
    let start = Instant::now();
    let mut queues = Queues::default();
    queues.push("normal", Priority::Normal, start);
    let later = start + AGE_STEP * 3;
    queues.push("now", Priority::Now, later);
    assert_eq!(queues.next(later).map(|q| q.task), Some("normal"), "waited past Now");
    // Equally urgent: the oldest first.
    let at = start + AGE_STEP * 10;
    queues.push("a", Priority::Soon, at);
    queues.push("b", Priority::Now, at + AGE_STEP);
    assert_eq!(queues.next(at + AGE_STEP).map(|q| q.task), Some("now"));
}
