//! A pool thread's priority for the system, following its job's level: the work nobody waits
//! for (`Background`, `Idle`) runs at the system's lower classes, so the window keeps the CPU
//! when the machine is busy (on Apple Silicon: the efficiency cores; the battery lasts). The
//! other levels keep the system's default, as every pool thread had before; raising them is
//! decided from measurements, never guessed. A thread changes class only when its job's
//! differs from the one it has (one call to the system then, none otherwise).
//!
//! Never a core of its own: the system's scheduler moves threads where there's room sooner
//! than a pinned thread waiting on a busy core.

use std::cell::Cell;

use super::Priority;

/// The class a thread runs at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// The system's default (every level but the two below).
    Default,
    /// Work nobody waits for right now.
    Utility,
    /// Only when there's nothing else.
    Background,
}

fn class_of(priority: Priority) -> Class {
    match priority {
        Priority::Now | Priority::Soon | Priority::Normal => Class::Default,
        Priority::Background => Class::Utility,
        Priority::Idle => Class::Background,
    }
}

thread_local! {
    /// The class this thread was last set to (`Default` as it starts).
    static CURRENT: Cell<Class> = const { Cell::new(Class::Default) };
}

/// This pool thread set to the class of `priority`, if it isn't already.
pub(super) fn follow(priority: Priority) {
    let wanted = class_of(priority);
    if CURRENT.with(Cell::get) == wanted {
        return;
    }
    if imp::set(wanted) {
        CURRENT.with(|c| c.set(wanted));
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Class;

    /// `qos_class_t`'s values (`<sys/qos.h>`).
    const QOS_CLASS_DEFAULT: u32 = 0x15;
    const QOS_CLASS_UTILITY: u32 = 0x11;
    const QOS_CLASS_BACKGROUND: u32 = 0x09;

    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn pthread_set_qos_class_self_np(qos_class: u32, relative_priority: i32) -> i32;
    }

    pub fn set(class: Class) -> bool {
        let qos = match class {
            Class::Default => QOS_CLASS_DEFAULT,
            Class::Utility => QOS_CLASS_UTILITY,
            Class::Background => QOS_CLASS_BACKGROUND,
        };
        // SAFETY: a libSystem call on the current thread only, with a valid class and no
        // pointer.
        #[allow(unsafe_code)]
        let done = unsafe { pthread_set_qos_class_self_np(qos, 0) };
        done == 0
    }
}

#[cfg(windows)]
mod imp {
    use super::Class;
    use std::ffi::c_void;

    /// `SetThreadPriority`'s levels.
    const THREAD_PRIORITY_NORMAL: i32 = 0;
    const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;
    const THREAD_PRIORITY_LOWEST: i32 = -2;

    #[allow(unsafe_code)]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
    }

    pub fn set(class: Class) -> bool {
        let priority = match class {
            Class::Default => THREAD_PRIORITY_NORMAL,
            Class::Utility => THREAD_PRIORITY_BELOW_NORMAL,
            Class::Background => THREAD_PRIORITY_LOWEST,
        };
        // SAFETY: kernel32 functions on the current thread's pseudo-handle (needs no closing).
        #[allow(unsafe_code)]
        let done = unsafe { SetThreadPriority(GetCurrentThread(), priority) };
        done != 0
    }
}

/// Elsewhere: the system's default for every level (nothing changed).
#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    use super::Class;

    pub fn set(class: Class) -> bool {
        class == Class::Default
    }
}

#[cfg(test)]
#[path = "../../tests/unit/work/qos.rs"]
mod tests;
