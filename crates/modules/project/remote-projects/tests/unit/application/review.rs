//! The review as a model: a conflict checked by choosing a side, "all" leaving conflicts to
//! be decided, nothing changed while transferring.

use super::*;

use reactive::Store;
use remote::{LocalEntry, RemoteEntry};

fn row(path: &str, action: Action, conflict: bool) -> Row {
    let local = Some(LocalEntry { path: path.into(), size: 1, modified: 1 });
    let remote = Some(RemoteEntry { path: path.into(), is_dir: false, size: 2, modified: 2 });
    let chosen = !conflict && matches!(action, Action::Download | Action::Upload);
    Row {
        change: Change { path: path.into(), action, conflict, chosen, remote, local },
        texts: None,
    }
}

fn reviewing(rows: Vec<Row>) -> Store<Review> {
    let mut store = Store::new(Review::default());
    store.send(ReviewMessage::Seed(Box::new(move |r, w| {
        r.rows.set(w, rows);
        r.phase.set(w, Phase::Review);
    })));
    store.drain();
    store
}

/// A conflict is checked by choosing a side (the server's first); "all" checks the others and
/// leaves it to be decided.
#[test]
fn a_conflict_waits_for_its_side() {
    let mut store = reviewing(vec![
        row("a.php", Action::Upload, false),
        row("b.php", Action::Upload, true),
        row("c.php", Action::DeleteRemote, false),
    ]);
    assert_eq!(store.model().checked_of(Reach::Every), (1, 2), "the conflict isn't counted");
    store.send(ReviewMessage::CheckAll(Reach::Every));
    store.drain();
    let chosen: Vec<bool> = store.model().rows.get().iter().map(|r| r.change.chosen).collect();
    assert_eq!(chosen, [true, false, true]);
    store.send(ReviewMessage::Toggle(1));
    store.drain();
    let conflict = &store.model().rows.get()[1].change;
    assert!(conflict.chosen && conflict.action == Action::Download, "the server's side");
    store.send(ReviewMessage::Take(1, false));
    store.drain();
    assert_eq!(store.model().rows.get()[1].change.action, Action::Upload, "ours");
}

/// While transferring, the list is locked; a stop is asked of the transfer.
#[test]
fn nothing_changes_while_transferring() {
    let mut store = reviewing(vec![row("a.php", Action::Upload, false)]);
    store.send(ReviewMessage::Seed(Box::new(|r, w| r.phase.set(w, Phase::Applying))));
    store.send(ReviewMessage::Toggle(0));
    store.send(ReviewMessage::CheckAll(Reach::Every));
    store.drain();
    assert!(store.model().rows.get()[0].change.chosen, "nothing unchecked meanwhile");
    assert!(!store.model().stopping());
    store.send(ReviewMessage::Stop);
    store.drain();
    assert!(store.model().stopping());
}
