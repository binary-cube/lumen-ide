use super::*;
use kernel::work::{AtOnce, Manual};
use reactive::Store;

/// A disk that saves under the file's name.
#[derive(Debug)]
struct Disk;

impl data_tables::files::ChartFiles for Disk {
    fn save(&self, path: &std::path::Path, _: &str) -> Result<String, kernel::Failure> {
        Ok(path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    }
}

/// A save runs and says how it went, once.
#[test]
fn a_save_is_said_once() {
    let mut store = Store::run_by(ChartWork::new(Arc::new(Disk)), Arc::new(AtOnce));
    store.send(ChartMessage::Save("/p/chart.svg".into(), "<svg/>".into()));
    for _ in 0..4 {
        store.drain();
    }
    assert!(!store.model().saving);
    let saved = store.model().saved.get().as_ref().and_then(Handoff::take);
    assert_eq!(saved, Some(Ok("chart.svg".into())));
    assert!(store.model().saved.get().as_ref().and_then(Handoff::take).is_none(), "once");
}

/// What an older asking prepared is let go.
#[test]
fn an_older_asking_is_let_go() {
    let mut store = Store::run_by(ChartWork::new(Arc::new(Disk)), Arc::new(Manual::default()));
    store.send(ChartMessage::Prepared(3, Err(Unready::NotConfigured)));
    store.drain();
    assert!(store.model().made.get().is_none(), "nothing was asked as 3");
}
