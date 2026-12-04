//! Where a declaration is used, as a model, on a pool the test runs: a newer declaration's
//! answer only; one with no rules finds nothing at once.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

fn query(name: &str) -> UsageQuery {
    UsageQuery {
        name: name.into(),
        kind: code_intelligence::SymbolKind::Function,
        language: "php".into(),
        declared_in: None,
        declared_line: 0,
    }
}

#[test]
fn only_the_newest_declaration_s_usages_are_kept() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(UsageSearch::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    let found = |line| -> Job { Box::new(move |_| vec![Usage { path: "a.php".into(), line }]) };
    store.send(UsageMessage::Search(Some(query("a")), Some(found(1))));
    store.drain();
    store.send(UsageMessage::Search(Some(query("b")), Some(found(2))));
    store.drain();
    assert!(store.model().result.get().is_none(), "searching");
    manual.run_all();
    store.drain();
    assert_eq!(store.model().result.get().as_deref().map(|u| u[0].line), Some(2));
    store.send(UsageMessage::Search(Some(query("c")), None));
    store.drain();
    assert_eq!(store.model().result.get().as_deref(), Some(&[][..]), "no rules: nothing");
}
