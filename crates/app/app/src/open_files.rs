//! How many files the process may hold open at once. A program started from the system's
//! launcher gets few (macOS: 256), and every terminal holds about five (its PTY twice, its
//! child's signal pipe, its event queue), every language server and watcher a few more: a
//! day's terminals in several windows reach it, and then nothing opens (a terminal, a file,
//! a socket). At startup the soft limit is raised toward the hard one, as far as
//! [`WANTED`]; the programs the app starts inherit it.

/// The open files asked for: macOS' `OPEN_MAX`, which every macOS accepts (its per-process
/// ceiling is far above), and far past what the app holds even with many windows.
#[cfg(unix)]
const WANTED: u64 = 10_240;

/// What the limit was and what it is now, when it was raised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Raised {
    pub(crate) from: u64,
    pub(crate) to: u64,
}

/// Raises the soft limit of open files toward [`WANTED`] (never past the hard limit, never
/// lowered). `Ok(None)`: it was already as high; `Err`: the system refused (the limit stays).
#[cfg(unix)]
pub(crate) fn raise() -> std::io::Result<Option<Raised>> {
    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: `getrlimit` only writes the struct it's given, which lives on this stack.
    #[allow(unsafe_code)]
    let read = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut limit) };
    if read != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let (from, hard) = (limit.rlim_cur, limit.rlim_max);
    let to = WANTED.min(hard);
    if to <= from {
        return Ok(None);
    }
    let raised = libc::rlimit { rlim_cur: to, rlim_max: hard };
    // SAFETY: `setrlimit` only reads the struct it's given.
    #[allow(unsafe_code)]
    let set = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const raised) };
    if set != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(Some(Raised { from, to }))
}

/// Windows has no such limit to raise (its handles are counted otherwise).
#[cfg(not(unix))]
pub(crate) fn raise() -> std::io::Result<Option<Raised>> {
    Ok(None)
}

#[cfg(test)]
#[path = "../tests/unit/open_files.rs"]
mod tests;
