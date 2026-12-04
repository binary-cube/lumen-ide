//! The pools' threads counted together.

use super::*;
use crate::work::{Pool, Priority};

/// A pool's threads are counted while they live, and the most there were is kept.
#[test]
fn the_pools_threads_are_counted_and_their_peak_kept() {
    let pool = Pool::new("test-budget", 3, Duration::from_millis(20));
    let (release, hold) = std::sync::mpsc::channel::<()>();
    let hold = std::sync::Arc::new(std::sync::Mutex::new(hold));
    for _ in 0..3 {
        let hold = std::sync::Arc::clone(&hold);
        pool.spawn(Priority::Soon, None, move || {
            let _ = hold.lock().map(|h| h.recv_timeout(Duration::from_secs(30)));
        });
    }
    crate::eventually::surely("the workers never started", Duration::from_secs(30), || {
        !(pool.workers() < 3)
    });
    let now = budget();
    assert!(now.alive >= 3 && now.peak >= now.alive, "{now:?}");
    assert!(now.limit >= 8 && now.limit <= 32);
    for _ in 0..3 {
        let _ = release.send(());
    }
}
