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
    fn open(&self, _: &Browser, _: &std::path::Path) -> Result<(), kernel::Failure> {
        Ok(())
    }

    fn open_default(&self, _: &std::path::Path) -> Result<(), kernel::Failure> {
        Ok(())
    }
}

/// The first read starts the look (nothing yet); the next has the list, the default first;
/// read again within a minute, nothing is looked for; after it, the same stamp reads nothing.
#[test]
fn the_list_is_looked_for_once_then_kept() {
    let clock = kernel::time::TestClock::stopped();
    let finder = Arc::new(Counting { looks: AtomicUsize::new(0), stamp: 7 });
    let mut known = Known::new((finder.clone(), Arc::new(Nowhere)), Arc::default());
    assert!(known.listed().is_none(), "being looked for");
    let listed = kernel::eventually::Wait::up_to(Duration::from_secs(10))
        .saying(|| "the browsers looked for".to_owned())
        .found(|| {
            known.listed().map(|l| l.iter().map(|b| b.browser.name.clone()).collect::<Vec<_>>())
        });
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
    assert_eq!(known.listed().map(<[Shown]>::len), Some(2));
}

/// Its own icon where the system gives one, put among the app's; our mark for another; the
/// generic one for the rest.
#[test]
fn a_browser_shows_its_own_icon_else_our_mark() {
    let pictures = Arc::<Pictures>::default();
    let finder = Arc::new(Counting { looks: AtomicUsize::new(0), stamp: 7 });
    let mut known = Known::new((finder, Arc::new(Nowhere)), Arc::clone(&pictures));
    let browser = |id: &str| Browser {
        id: id.into(),
        name: id.into(),
        program: browsers::Program::Command(id.into()),
        default: false,
    };
    let picture = || Some(Picture { side: 1, rgba: vec![255, 0, 0, 255] });
    known.show(vec![
        (browser("chrome"), picture()),
        (browser("firefox"), None),
        (browser("other"), picture()),
        (browser("another"), None),
    ]);
    let shown: Vec<_> = known.list.as_ref().unwrap().iter().map(|s| s.icon).collect();
    let own = [PICTURED[0], PICTURED[1]];
    assert_eq!(shown, [Some(own[0]), Some("browser-firefox"), Some(own[1]), None]);
    let mut icons = icons::Icons::builtin();
    icons.register_pictures(pictures);
    for name in own {
        assert!(icons.id(name).is_some_and(icons::Icons::is_colored), "{name}");
    }
    assert!(icons.id(PICTURED[2]).is_none());
}
