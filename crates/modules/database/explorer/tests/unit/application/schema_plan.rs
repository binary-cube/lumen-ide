//! What the structure's window asks of its source's worker: a table pointed to read once, a
//! plan asked only when the changes change, what's lost confirmed again for a new plan.

use super::*;
use crate::fake::{FakeDb, FakeDriver, Manual, counted_wake};
use crate::worker::SessionWorker;
use database::DataSourceId;
use reactive::Store;

fn connected() -> (Manual, SessionWorker, Store<SchemaPlan>) {
    let manual = Manual::new();
    let driver = FakeDriver::new(FakeDb::users(3), true);
    let worker =
        SessionWorker::new(driver.source(DataSourceId::new()), (manual.runtime(), None), None);
    let mut store = Store::new(SchemaPlan::default());
    store.send(PlanMessage::Connect(worker.client(counted_wake().0)));
    store.drain();
    (manual, worker, store)
}

/// A table a key points to is read once, however often the form asks.
#[test]
fn a_table_pointed_to_is_read_once() {
    let (manual, _worker, mut store) = connected();
    let users = TableRef::new("users");
    for _ in 0..3 {
        let want = PlanMessage::Want { changes: Err(String::new()), pointed: vec![users.clone()] };
        store.send(want);
        store.drain();
    }
    assert_eq!(manual.jobs(), 1, "asked once");
    manual.run_all();
    store.send(PlanMessage::Take);
    store.drain();
    assert!(store.model().structures.get().contains_key(&users));
    assert!(!store.model().busy());
}

/// A plan given for the changes shown is the one read; confirming it again is asked for a
/// new one; a catalog's change is planned here.
#[test]
fn a_plan_is_the_changes_own_and_a_new_one_asks_to_confirm_again() {
    let (_manual, _worker, mut store) = connected();
    let preview = AlterPreview {
        script: database::transaction::Script {
            before: Vec::new(),
            begin: String::new(),
            steps: Vec::new(),
            commit: String::new(),
            rollback: String::new(),
            after: Vec::new(),
            stale: Vec::new(),
        },
        rewritten: Vec::new(),
    };
    store.send(PlanMessage::PlannedHere(Some(preview)));
    store.send(PlanMessage::Confirm(true));
    store.drain();
    assert!(matches!(store.model().plan_of(&[]), Some(Ok(Some(_)))));
    assert!(
        store.model().plan_of(&[SchemaChange::DropTable { table: TableRef::new("t") }]).is_none()
    );
    // Other changes: planned again, the confirmation asked again.
    let changes = vec![SchemaChange::DropTable { table: TableRef::new("users") }];
    store.send(PlanMessage::Want { changes: Ok(changes), pointed: Vec::new() });
    store.drain();
    assert!(!*store.model().confirmed.get());
    assert!(store.model().busy(), "the plan asked");
}
