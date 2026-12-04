use super::*;
use crate::control::Control;

#[derive(Debug)]
struct Pane;

impl Control for Pane {}

impl ResultPane for Pane {
    fn set_rows(&mut self, _rows: Lent, _epoch: u64, _held: Held) {}
    fn paint(&mut self, _paint: ViewerPaint<'_>) {}
}

#[derive(Debug)]
struct Provider(&'static str);

impl ResultPaneProvider for Provider {
    fn id(&self) -> &'static str {
        self.0
    }
    fn icon(&self) -> &'static str {
        "chart"
    }
    fn title(&self) -> String {
        self.0.to_owned()
    }
    fn make(&self) -> Box<dyn ResultPane> {
        Box::new(Pane)
    }
}

/// A load's providers: one per id, the last kept, in the order they came.
#[test]
fn a_load_s_providers_are_kept_once_per_id() {
    let kept = by_id(vec![
        Arc::new(Provider("test-pane")),
        Arc::new(Provider("other-pane")),
        Arc::new(Provider("test-pane")),
    ]);
    let ids: Vec<&str> = kept.iter().map(|p| p.id()).collect();
    assert_eq!(ids, ["other-pane", "test-pane"]);
}
