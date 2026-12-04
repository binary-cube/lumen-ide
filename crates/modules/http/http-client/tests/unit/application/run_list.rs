//! A project's runs as a model: numbered as they begin, the oldest past what's kept let go,
//! the responses' memory budget applied as each one ends.

use super::*;

use std::path::Path;
use std::time::Instant;

use kernel::work::Cancel;
use reactive::Store;

fn run() -> Run {
    Run {
        id: kernel::id::new_uuid(),
        number: 0,
        file: PathBuf::from("/p/api.http"),
        label: "x".into(),
        method: "GET".into(),
        hash: 0,
        line: 0..1,
        line_number: 0,
        state: RunState::Running,
        started: Instant::now(),
        cancel: Cancel::new(),
    }
}

/// A response of `bytes` bytes held in memory, saved to a file or not, read as JSON or not.
fn done(bytes: usize, saved: bool, json: bool) -> RunState {
    RunState::Done(Arc::new(Outcome {
        request: http_requests::vars::ResolvedRequest {
            method: "GET".into(),
            url: "https://e.com".into(),
            headers: Vec::new(),
            body: Vec::new(),
            secret: false,
            secrets: Vec::new(),
        },
        response: http_requests::transport::Incoming {
            status: 200,
            reason: "OK".into(),
            version: "HTTP/1.1".into(),
            headers: Vec::new(),
            body: http_requests::transport::IncomingBody::Memory(vec![b'x'; bytes]),
            url: "https://e.com".into(),
            hops: Vec::new(),
            timings: http_requests::transport::Timings::default(),
        },
        saved: saved.then(|| PathBuf::from("/p/saved.json")),
        kept: None,
        json: json.then(|| Arc::new(serde_json::json!(1))),
        script: None,
    }))
}

/// Begun runs, ended as `states` say, on runs holding at most `budget` bytes.
fn ended(budget: usize, states: Vec<RunState>) -> Store<RunList> {
    let mut store = Store::new(RunList::with_budget(budget));
    for state in states {
        let run = run();
        let id = run.id;
        store.send(RunMessage::Begun(Box::new(run)));
        store.send(RunMessage::Ended(id, state));
    }
    store.drain();
    store
}

#[test]
fn runs_are_numbered_and_the_oldest_past_what_s_kept_go() {
    let mut store = Store::new(RunList::default());
    let first = run();
    let first_id = first.id;
    store.send(RunMessage::Begun(Box::new(first)));
    store.drain();
    assert_eq!(store.model().runs.get()[0].number, 1);
    assert_eq!(store.model().reveal, Some(first_id), "the one just begun: shown");
    for _ in 0..KEPT {
        store.send(RunMessage::Begun(Box::new(run())));
    }
    store.drain();
    let runs = store.model().runs.get();
    assert_eq!(runs.len(), KEPT);
    assert!(runs.iter().all(|r| r.id != first_id), "the oldest let go");
    assert_eq!(runs.last().map(|r| r.number), Some(KEPT as u32 + 1));
}

#[test]
fn past_the_budget_the_oldest_saved_bodies_are_left_in_their_files() {
    let store =
        ended(80, vec![done(40, false, false), done(40, true, false), done(40, true, false)]);
    let in_memory: Vec<bool> = store
        .model()
        .runs
        .get()
        .iter()
        .map(|r| match &r.state {
            RunState::Done(o) => {
                matches!(o.response.body, http_requests::transport::IncomingBody::Memory(_))
            }
            _ => false,
        })
        .collect();
    assert_eq!(in_memory, [true, false, true], "not saved: kept; the oldest saved: let go");
    let RunState::Done(o) = &store.model().runs.get()[1].state else { panic!() };
    assert!(matches!(
        &o.response.body,
        http_requests::transport::IncomingBody::File { path, len: 40 } if path == Path::new("/p/saved.json")
    ));
}

/// Bodies with no file to be left in (`# @no-log`, small), past the budget: their JSON read
/// is let go (oldest first), the body kept; the memory told counts the JSON too.
#[test]
fn past_the_budget_unsaved_bodies_let_their_json_go() {
    let store = ended(usize::MAX, vec![done(10, false, true), done(10, false, true)]);
    assert_eq!(store.model().memory(), 100, "bodies and their JSON (five times)");
    let store = ended(70, vec![done(10, false, true), done(10, false, true)]);
    let json: Vec<bool> = store
        .model()
        .runs
        .get()
        .iter()
        .map(|r| matches!(&r.state, RunState::Done(o) if o.json.is_some()))
        .collect();
    assert_eq!(json, [false, true], "the oldest's JSON let go, its body kept");
    assert_eq!(store.model().memory(), 60);
}

/// What changes nothing moves no generation (the views redo nothing).
#[test]
fn what_changes_nothing_moves_nothing() {
    let mut store = Store::new(RunList::default());
    store.send(RunMessage::Begun(Box::new(run())));
    store.drain();
    let before = store.generation();
    store.send(RunMessage::Removed(kernel::id::new_uuid()));
    store.send(RunMessage::ClearedFinished);
    store.send(RunMessage::Revealed(kernel::id::new_uuid()));
    store.drain();
    assert_eq!(store.generation(), before);
}
