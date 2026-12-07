//! A mapped file made shorter by another program (a log emptied with `> file`, rotated by
//! truncation): its pages past the new end can't be read, and on Unix reading one stops the
//! process (`SIGBUS`). The mapped text looks at the file's length again every few
//! milliseconds and reads only as far as it goes, but a read in between would still fault.
//!
//! So each mapping of a user's file is registered here while it lives, and a handler of the
//! signal takes the faults that fall in one of them: the page is replaced by a page of zeros
//! (an anonymous one, mapped over it), and the read goes on — what it reads is no text (the
//! text is checked again at every read). The mapping remembers where it was mended: it's
//! read only up to there from then on (the file grown back shows through a new mapping, made
//! when the file's change is read again, never as zeros). A fault anywhere else goes to the
//! handler that was there before (the runtime's, which reports a stack overflow), or to the
//! system's.
//!
//! Its limit: a library installing its own handler later without passing faults on takes
//! them all, ours too (a crash reporter loaded late would).
//!
//! Windows needs none of it: a file mapped can't be made shorter there.

use std::sync::atomic::{AtomicUsize, Ordering};

/// How many mappings are guarded at once: one per large file open (a mapping past it is
/// read without the guard, as any mapping is).
pub(super) const SLOTS: usize = 64;

/// A guarded range: its start and length (0: a free slot), and the offset of its first page
/// mended (`usize::MAX`: none). Written by the mapping's owner, read and marked by the
/// signal's handler (atomics only: nothing there may lock or allocate).
#[derive(Debug)]
pub(super) struct Slot {
    start: AtomicUsize,
    len: AtomicUsize,
    mended: AtomicUsize,
}

/// A table of slots (the process's, or a test's own).
pub(super) type Slots = [Slot; SLOTS];

/// A table of free slots.
pub(super) const fn slots() -> Slots {
    [const {
        Slot {
            start: AtomicUsize::new(0),
            len: AtomicUsize::new(0),
            mended: AtomicUsize::new(usize::MAX),
        }
    }; SLOTS]
}

// process-wide: a signal's handler is the process's, and it can only read statics.
static GUARDED: Slots = slots();

// process-wide: the handler installed once for the process.
static INSTALLED: std::sync::Once = std::sync::Once::new();

// process-wide: the handler ours replaced (kept before ours is put in place).
static PREVIOUS: std::sync::OnceLock<libc::sigaction> = std::sync::OnceLock::new();

// process-wide: the system's page size, read once (the handler can't ask for it; 0: unknown,
// no guard).
static PAGE: AtomicUsize = AtomicUsize::new(0);

/// A mapping guarded while this lives: dropped before the mapping is (it's declared before
/// it in its owner), so no page of a mapping gone is ever replaced.
#[derive(Debug)]
pub(super) struct Guard {
    slot: Option<(&'static Slots, usize)>,
}

impl Guard {
    /// `bytes` (a mapping of a user's file) guarded; without a free slot they're read
    /// unguarded.
    pub(super) fn of(bytes: &[u8]) -> Self {
        install();
        if PAGE.load(Ordering::Acquire) == 0 {
            return Self { slot: None };
        }
        Self::in_table(&GUARDED, bytes)
    }

    /// `bytes` registered in `table`.
    pub(super) fn in_table(table: &'static Slots, bytes: &[u8]) -> Self {
        let (start, len) = (bytes.as_ptr() as usize, bytes.len());
        if len == 0 {
            return Self { slot: None };
        }
        for (i, slot) in table.iter().enumerate() {
            // The length first: a slot is taken by its length, its start written after (the
            // handler reads a start of 0 as free).
            if slot.len.compare_exchange(0, len, Ordering::AcqRel, Ordering::Relaxed).is_ok() {
                slot.mended.store(usize::MAX, Ordering::Release);
                slot.start.store(start, Ordering::Release);
                return Self { slot: Some((table, i)) };
            }
        }
        tracing::debug!(guarded = SLOTS, "a mapped file read without a guard");
        Self { slot: None }
    }

    /// How far the mapping may be read: up to its first page mended (none: all of it).
    pub(super) fn readable(&self) -> usize {
        self.slot
            .and_then(|(table, i)| table.get(i))
            .map_or(usize::MAX, |slot| slot.mended.load(Ordering::Acquire))
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let Some(slot) = self.slot.and_then(|(table, i)| table.get(i)) else { return };
        slot.start.store(0, Ordering::Release);
        slot.len.store(0, Ordering::Release);
    }
}

/// The handler put in place, once for the process: the one there before kept first (a fault
/// coming meanwhile finds it), then ours. No page size known: no guard.
fn install() {
    INSTALLED.call_once(|| {
        // SAFETY: `sysconf` reads a constant of the system; `sigaction` reads the action in
        // place, then installs a handler that only reads and marks atomics and calls `mmap`
        // (a system call that takes no lock of ours).
        #[allow(unsafe_code)]
        unsafe {
            let Ok(page) = usize::try_from(libc::sysconf(libc::_SC_PAGESIZE)) else { return };
            if !page.is_power_of_two() {
                return;
            }
            let mut previous: libc::sigaction = std::mem::zeroed();
            if libc::sigaction(libc::SIGBUS, std::ptr::null(), &mut previous) != 0 {
                return;
            }
            let _ = PREVIOUS.set(previous);
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_fault as *const () as usize;
            // On the alternate stack (a stack overflow lands here too, then goes on).
            action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            libc::sigemptyset(&mut action.sa_mask);
            if libc::sigaction(libc::SIGBUS, &action, std::ptr::null_mut()) != 0 {
                tracing::warn!("the mapped files' guard isn't in place");
                return;
            }
            PAGE.store(page, Ordering::Release);
        }
    });
}

/// The slot whose range holds `addr`, in `table`.
pub(super) fn guarding(table: &Slots, addr: usize) -> Option<&Slot> {
    table.iter().find(|slot| {
        let start = slot.start.load(Ordering::Acquire);
        let len = slot.len.load(Ordering::Acquire);
        start != 0 && addr >= start && addr - start < len
    })
}

// a foreign signature: a signal's handler, as `sigaction` calls it.
#[allow(unsafe_code)]
extern "C" fn on_fault(
    signal: libc::c_int,
    info: *mut libc::siginfo_t,
    context: *mut libc::c_void,
) {
    // SAFETY: the system hands a valid `siginfo_t` to a handler installed with `SA_SIGINFO`.
    let addr = unsafe { info.as_ref() }.map_or(0, |i| unsafe { i.si_addr() } as usize);
    let page = PAGE.load(Ordering::Acquire);
    if page != 0
        && let Some(slot) = guarding(&GUARDED, addr)
    {
        let at = addr & !(page - 1);
        // SAFETY: the page is inside a mapping registered by its owner and still alive (its
        // guard goes before it); a page of zeros mapped over it in place, read only.
        let mapped = unsafe {
            libc::mmap(
                at as *mut libc::c_void,
                page,
                libc::PROT_READ,
                libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_FIXED,
                -1,
                0,
            )
        };
        if mapped != libc::MAP_FAILED {
            let start = slot.start.load(Ordering::Acquire);
            slot.mended.fetch_min(at.saturating_sub(start), Ordering::AcqRel);
            return;
        }
    }
    // Not ours (or not mended): what was there before.
    let Some(previous) = PREVIOUS.get() else { return default(signal) };
    match previous.sa_sigaction {
        // A fault ignored would only come again: the system's action instead.
        libc::SIG_DFL | libc::SIG_IGN => default(signal),
        handler if previous.sa_flags & libc::SA_SIGINFO != 0 => {
            // SAFETY: the previous handler, installed with `SA_SIGINFO`: called as it expects.
            let handler: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) =
                unsafe { std::mem::transmute(handler) };
            handler(signal, info, context);
        }
        handler => {
            // SAFETY: the previous handler, a plain one: called as it expects.
            let handler: extern "C" fn(libc::c_int) = unsafe { std::mem::transmute(handler) };
            handler(signal);
        }
    }
}

/// The system's own action back for `signal`: the faulting read runs again and stops the
/// process, as it would have without us.
#[allow(unsafe_code)]
fn default(signal: libc::c_int) {
    // SAFETY: resetting a signal's action to the default one.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = libc::SIG_DFL;
        libc::sigaction(signal, &action, std::ptr::null_mut());
    }
}

#[cfg(test)]
#[path = "../../tests/unit/large/truncated.rs"]
mod tests;
