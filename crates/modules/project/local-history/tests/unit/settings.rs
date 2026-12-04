use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// What the history holds is counted in the background: not known at once, then known, the
/// settings told (`poll`) and the app woken; asked again while fresh, not counted again.
#[test]
fn the_history_is_counted_in_the_background() {
    let counts = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&counts);
    let settings = HistorySettings::new(Arc::new(move |_: &std::path::Path| {
        counted.fetch_add(1, Ordering::Relaxed);
        (3, 2)
    }));
    let woken = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&woken);
    let wake: kernel::Wake = Arc::new(move || flag.store(true, Ordering::Release));
    let dir = std::path::Path::new("/data/history");
    assert_eq!(settings.counted(dir, Some(&wake)), None, "not counted yet");
    kernel::eventually::surely("the count to end", Duration::from_secs(10), || {
        woken.load(Ordering::Acquire)
    });
    assert!(settings.poll(), "the settings are told");
    assert_eq!(settings.counted(dir, None), Some((3, 2)));
    assert_eq!(counts.load(Ordering::Relaxed), 1, "fresh: not counted again");
    // Another project's history asked about: the first one's figure goes.
    assert_eq!(settings.counted(&dir.join("elsewhere"), None), None);
    assert_eq!(settings.usage.read(|s| s.model().of(dir)), None);
}
