use super::*;
use ui_components::Upkeep;

fn settled(view: &mut ChartFileView) {
    kernel::eventually::surely("read", std::time::Duration::from_secs(10), || {
        if !(view.is_loading()) {
            return true;
        }
        view.poll();
        false
    });
}

/// A document's tables are found on a worker; the first is drawn, the others offered.
#[test]
fn a_document_s_tables_are_found_and_the_first_drawn() {
    let mut view = ChartFileView::default();
    let json = r#"{"a": [{"x": 1, "y": 2}, {"x": 2, "y": 3}], "b": [{"k": "u", "v": 5}, {"k": "w", "v": 6}]}"#;
    view.set_data(&ChartOf { name: "data.json".into(), text: Arc::from(json) });
    settled(&mut view);
    assert_eq!(view.found().len(), 2);
    assert_eq!(view.shown(), 0);
    assert_eq!(view.found()[0].path, "$.a");
    view.show(1);
    assert_eq!(view.shown(), 1);
}

/// Text that holds no table says so, never fails.
#[test]
fn text_without_a_table_says_so() {
    let mut view = ChartFileView::default();
    view.set_data(&ChartOf { name: "notes.txt".into(), text: Arc::from("just words") });
    settled(&mut view);
    assert!(view.read() && view.found().is_empty());
}
