use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A finder counting its looks, its list and stamp fixed.
struct Counting {
    looks: AtomicUsize,
    stamp: u64,
}

impl BrowserFinder for Counting {
    fn installed(&self) -> Vec<Browser> {
        self.looks.fetch_add(1, Ordering::SeqCst);
        vec![
            Browser {
                id: "b".into(),
                name: "Beta".into(),
                program: browsers::Program::Command("b".into()),
                default: false,
            },
            Browser {
                id: "a".into(),
                name: "Alpha".into(),
                program: browsers::Program::Command("a".into()),
                default: true,
            },
        ]
    }

    fn stamp(&self) -> u64 {
        self.stamp
    }
}

struct Nowhere;

impl BrowserLauncher for Nowhere {
    fn open(&self, _: &Browser, _: &std::path::Path) -> Result<(), String> {
        Ok(())
    }

    fn open_default(&self, _: &std::path::Path) -> Result<(), String> {
        Ok(())
    }
}

/// The first read starts the look (nothing yet); the next has the list, the default first;
/// read again within a minute, nothing is looked for; after it, the same stamp reads nothing.
#[test]
fn the_list_is_looked_for_once_then_kept() {
    let clock = kernel::time::TestClock::stopped();
    let finder = Arc::new(Counting { looks: AtomicUsize::new(0), stamp: 7 });
    let mut known = Known::new(finder.clone(), Arc::new(Nowhere));
    assert!(known.listed().is_none(), "being looked for");
    let listed = kernel::eventually::Wait::up_to(Duration::from_secs(10))
        .saying(|| "the browsers looked for".to_owned())
        .found(|| known.listed().map(|l| l.iter().map(|b| b.name.clone()).collect::<Vec<_>>()));
    assert_eq!(listed, ["Alpha", "Beta"]);
    known.listed();
    assert_eq!(finder.looks.load(Ordering::SeqCst), 1, "kept within the minute");
    clock.advance(LOOK_AGAIN);
    known.listed();
    let ended = kernel::eventually::Wait::up_to(Duration::from_secs(10))
        .saying(|| "the second look ended".to_owned())
        .until(|| {
            known.listed();
            !known.look.is_busy()
        });
    assert!(ended);
    assert_eq!(finder.looks.load(Ordering::SeqCst), 1, "the same stamp: nothing read again");
    assert_eq!(known.listed().map(<[Browser]>::len), Some(2));
}
