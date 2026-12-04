use super::*;
use crate::module_manager::tests::alone;

/// What a window is made from, told by the ids a window shows: its tool windows, its
/// languages, its viewers, the modules running.
fn shape(support: &LanguageSupport) -> (Vec<&'static str>, Vec<String>, usize, usize) {
    let tools = support.tools.iter().map(|t| t.id()).collect();
    let languages =
        support.languages.languages().iter().map(|l| l.id.as_str().to_owned()).collect();
    (tools, languages, support.viewers.len(), support.module_count)
}

/// The load on its way is polled: waiting until the worker sends it, then there once.
#[test]
fn a_reloading_says_when_its_load_is_there() {
    if !alone("reload::tests::a_reloading_says_when_its_load_is_there") {
        return;
    }
    let (old, _) = load();
    let (send, received) = std::sync::mpsc::channel::<()>();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let _ = send.send(());
    });
    let reloading = Reloading::start(&old, Some(wake));
    assert!(old.manager.stopped(), "the old load's modules stopped first");
    received.recv_timeout(std::time::Duration::from_secs(120)).unwrap();
    assert!(matches!(reloading.poll(), Polled::Done(_)));
    assert!(matches!(reloading.poll(), Polled::Failed), "sent once: the worker is gone");
}

/// The load's way back lets its sender go before it wakes the loop: woken by a worker that
/// panicked, the loop sees it gone (never "still loading", with nothing to wake it again).
#[test]
fn the_worker_s_end_is_seen_when_it_wakes() {
    let (send, received) = std::sync::mpsc::channel::<(LanguageSupport, Themes)>();
    let received = Arc::new(std::sync::Mutex::new(received));
    let seen = Arc::new(std::sync::Mutex::new(None));
    let (looked, at) = (Arc::clone(&received), Arc::clone(&seen));
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let gone = matches!(
            looked.lock().unwrap().try_recv(),
            Err(std::sync::mpsc::TryRecvError::Disconnected)
        );
        *at.lock().unwrap() = Some(gone);
    });
    drop(Woken { send: Some(send), wake: Some(wake) });
    assert_eq!(*seen.lock().unwrap(), Some(true), "woken with the worker already gone");
}

/// The tests needing a module of their own (plan 109).
#[path = "../integration/reload.rs"]
mod integration;
