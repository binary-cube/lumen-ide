//! A document's tables as a model, on a pool the test runs: found, the first drawn; a newer
//! read's answer only.

use super::*;

use kernel::work::{Manual, Runner};
use reactive::Store;

#[test]
fn the_tables_found_and_one_drawn() {
    let manual = Arc::new(Manual::new());
    let mut store = Store::run_by(ChartTables::default(), Arc::clone(&manual) as Arc<dyn Runner>);
    let json = r#"{"a": [{"x": 1}, {"x": 2}], "b": [{"k": "u"}, {"k": "w"}]}"#;
    store.send(TablesMessage::Read(ChartOf { name: "data.json".into(), text: Arc::from(json) }));
    store.drain();
    assert!(store.model().reading());
    store.send(TablesMessage::Found(0, Vec::new()));
    store.drain();
    assert!(store.model().reading(), "an older read's answer is let go");
    manual.run_all();
    store.drain();
    assert_eq!(store.model().found().len(), 2);
    store.send(TablesMessage::Show(1));
    store.send(TablesMessage::Show(9));
    store.drain();
    assert_eq!(*store.model().shown.get(), 1);
}
