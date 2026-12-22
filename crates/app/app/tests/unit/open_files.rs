#[cfg(unix)]
use super::*;

/// Raised, the soft limit is at least what was asked (or the hard limit), and asking again
/// changes nothing.
#[cfg(unix)]
#[test]
fn the_open_files_limit_is_raised_once() {
    let first = raise().expect("the limit read and set");
    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: as in `raise`.
    #[allow(unsafe_code)]
    let read = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut limit) };
    assert_eq!(read, 0);
    let (now, hard) = (limit.rlim_cur, limit.rlim_max);
    assert!(now >= WANTED.min(hard), "the soft limit is {now}");
    if let Some(raised) = first {
        assert!(raised.to > raised.from && raised.to == now);
    }
    assert_eq!(raise().expect("read again"), None, "already as high");
}
