use super::*;

/// A condition is asked until it holds; one that never does ends at the limit, and `surely`
/// then says what it waited for.
#[test]
fn a_wait_ends_when_it_holds_or_at_its_limit() {
    let mut asked = 0;
    assert!(until(Duration::from_secs(5), || {
        asked += 1;
        asked == 3
    }));
    assert_eq!(asked, 3);
    let started = Instant::now();
    assert!(!until(Duration::from_millis(30), || false));
    assert!(started.elapsed() >= Duration::from_millis(30));
    let mut tries = 0;
    assert_eq!(
        found("the third", Duration::from_secs(5), || {
            tries += 1;
            (tries == 3).then_some(tries)
        }),
        3
    );
    let failed = std::panic::catch_unwind(|| surely("the answer", Duration::ZERO, || false));
    let message = failed.unwrap_err().downcast::<String>().unwrap();
    assert!(message.contains("the answer"), "{message}");
}

/// The fluent wait: a message written when the time is up, a shared deadline, a quiet
/// moment that must hold, frames run for a while.
#[test]
fn a_wait_says_what_was_there_holds_and_runs_frames() {
    let seen = std::cell::Cell::new(0);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Wait::up_to(Duration::from_millis(20))
            .saying(|| format!("last seen {}", seen.get()))
            .surely(|| {
                seen.set(seen.get() + 1);
                false
            });
    }));
    let message = failed.unwrap_err().downcast::<String>().unwrap();
    assert!(message.contains(&format!("last seen {}", seen.get())), "{message}");
    let deadline = Instant::now() + Duration::from_secs(5);
    assert_eq!(Wait::till(deadline).found(|| Some(4)), 4);
    let mut frames = 0;
    Wait::up_to(Duration::from_millis(30)).every(Duration::from_millis(5)).frames(|| frames += 1);
    assert!(frames >= 2, "{frames}");
    Wait::up_to(Duration::from_millis(10)).holds("quiet", || true);
    let broke = std::panic::catch_unwind(|| {
        Wait::up_to(Duration::from_secs(5)).holds("nothing read again", || false);
    });
    let message = broke.unwrap_err().downcast::<String>().unwrap();
    assert_eq!(*message, "nothing read again");
}

/// A value that settles is given once it stayed the same for the quiet time; one that keeps
/// changing fails at the limit.
#[test]
fn a_steady_value_is_given_once_quiet() {
    let mut asked = 0;
    let settled = Wait::up_to(Duration::from_secs(5)).every(Duration::from_millis(2)).steady(
        Duration::from_millis(20),
        || {
            asked += 1;
            asked.min(5)
        },
    );
    assert_eq!(settled, 5);
    let mut n = 0;
    let moving = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Wait::up_to(Duration::from_millis(30)).steady(Duration::from_secs(1), || {
            n += 1;
            n
        })
    }));
    assert!(moving.is_err());
}
