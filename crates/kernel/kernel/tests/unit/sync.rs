use std::sync::{Arc, Mutex, RwLock};

use super::*;

#[test]
fn a_poisoned_mutex_is_taken_as_it_was_left() {
    let shared = Arc::new(Mutex::new(1));
    let held = Arc::clone(&shared);
    let _ = std::thread::spawn(move || {
        let mut value = held.locked();
        *value = 2;
        panic!("the holder fails");
    })
    .join();
    assert!(shared.is_poisoned());
    assert_eq!(*shared.locked(), 2);
}

#[test]
fn a_poisoned_rwlock_is_read_and_written() {
    let shared = Arc::new(RwLock::new(1));
    let held = Arc::clone(&shared);
    let _ = std::thread::spawn(move || {
        let mut value = held.write_locked();
        *value = 2;
        panic!("the writer fails");
    })
    .join();
    assert_eq!(*shared.read_locked(), 2);
    *shared.write_locked() = 3;
    assert_eq!(*shared.read_locked(), 3);
}

/// A shut gate holds whoever comes until it's opened.
#[test]
fn a_gate_holds_until_opened() {
    let gate = std::sync::Arc::new(Gate::default());
    gate.pass();
    gate.shut();
    let through = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (g, t) = (std::sync::Arc::clone(&gate), std::sync::Arc::clone(&through));
    let waiting = std::thread::spawn(move || {
        g.pass();
        t.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    std::thread::sleep(std::time::Duration::from_millis(30));
    assert!(!through.load(std::sync::atomic::Ordering::SeqCst), "held");
    gate.open();
    waiting.join().unwrap();
    assert!(through.load(std::sync::atomic::Ordering::SeqCst));
}
