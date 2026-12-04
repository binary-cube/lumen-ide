use super::*;
use crate::fake::FakeRepository;
use kernel::work::AtOnce;
use reactive::Store;

fn looks() -> Looks {
    Looks {
        mark: |c| LineMark { lines: c.lines.clone(), kind: workbench_model::MarkKind::Modified },
        annotations: |_, _, lines| vec![None; lines],
    }
}

fn store(repo: FakeRepository) -> Store<Decorated> {
    Store::run_by(Decorated::new(Arc::new(repo), looks()), Arc::new(AtOnce))
}

fn settle(store: &mut Store<Decorated>) {
    for _ in 0..6 {
        store.drain();
    }
}

fn shown(id: DocumentId, version: u64) -> Shown {
    Shown { id, path: Some("a.txt".into()), version, lines: 3, now: Instant::now() }
}

/// Looked at, `HEAD` is known; a document shown has its committed text read in a batch, then
/// its changed lines asked of the gutter diff (once per version).
#[test]
fn a_document_shown_is_read_then_diffed() {
    let repo = FakeRepository {
        committed_texts: vec![("a.txt".into(), "one\ntwo\n".into())],
        ..FakeRepository::default()
    };
    *repo.head.lock().unwrap() = Some("c1".into());
    let mut store = store(repo);
    store.send(DecoMessage::Look);
    settle(&mut store);
    assert!(store.model().known);
    let doc = DocumentId::next();
    store.send(DecoMessage::Sync(shown(doc, 1)));
    settle(&mut store);
    let base = store.model().docs[&doc].base.clone();
    assert_eq!(
        base.map(|(h, t)| (h, t.as_deref().map(str::to_owned))),
        Some(("c1".into(), Some("one\ntwo\n".into())))
    );
    store.send(DecoMessage::Sync(shown(doc, 1)));
    settle(&mut store);
    assert_eq!(store.model().take_diffs().len(), 1, "its lines asked once");
    store.send(DecoMessage::Sync(shown(doc, 1)));
    settle(&mut store);
    assert!(store.model().take_diffs().is_empty(), "not again for the same version");
    store.send(DecoMessage::Diffed(vec![(doc, 1, Vec::new())]));
    settle(&mut store);
    assert_eq!(store.model().docs[&doc].version, Some(1));
}

/// A new `HEAD` after the first look is announced once; annotations asked read the blame.
#[test]
fn a_new_head_is_announced_and_a_blame_read() {
    let repo = FakeRepository::default();
    *repo.head.lock().unwrap() = Some("c1".into());
    let repo = Arc::new(repo);
    let mut store = Store::run_by(
        Decorated::new(Arc::clone(&repo) as Arc<dyn Repository>, looks()),
        Arc::new(AtOnce),
    );
    store.send(DecoMessage::Look);
    settle(&mut store);
    assert!(store.model().announce.get().is_none(), "the first look announces nothing");
    *repo.head.lock().unwrap() = Some("c2".into());
    store.send(DecoMessage::Look);
    settle(&mut store);
    let event = store.model().announce.get().as_ref().and_then(Handoff::take);
    assert_eq!(event.and_then(|e| e.head), Some("c2".into()));
    let doc = DocumentId::next();
    store.send(DecoMessage::Annotate(doc, true));
    store.send(DecoMessage::Sync(shown(doc, 1)));
    settle(&mut store);
    assert!(store.model().docs[&doc].blame.is_some());
}

/// A document shown before `HEAD` is known (its look answering in the same batch, after
/// it) is synced once it is, never lost.
#[test]
fn a_document_shown_before_head_is_known_is_read_after() {
    let repo = FakeRepository {
        committed_texts: vec![("a.txt".into(), "one\n".into())],
        ..FakeRepository::default()
    };
    *repo.head.lock().unwrap() = Some("c1".into());
    let mut store = store(repo);
    let doc = DocumentId::next();
    store.send(DecoMessage::Sync(shown(doc, 1)));
    store.send(DecoMessage::Looked(0, None));
    store.drain();
    assert!(!store.model().docs.contains_key(&doc), "not known yet");
    store.send(DecoMessage::Look);
    settle(&mut store);
    assert!(store.model().docs[&doc].base.is_some(), "read once HEAD was known");
}
