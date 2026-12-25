use super::super::fake;
use super::*;

/// Two windows: the first with three projects, the second with one.
fn groups() -> (Groups, [WindowId; 4]) {
    let mut groups = Groups::default();
    let a = groups.open(fake::window(100).0).id();
    let b = groups.add(a).unwrap().id();
    let c = groups.add(a).unwrap().id();
    let d = groups.open(fake::window(200).0).id();
    (groups, [a, b, c, d])
}

fn seats(groups: &Groups, of: WindowId) -> Vec<WindowId> {
    groups.of(of).map(|g| g.seats().collect()).unwrap_or_default()
}

/// The keys and the mouse are for the project on screen; a change of the system's look for
/// every one; another window's projects hear nothing.
#[test]
fn a_window_s_events_go_to_the_project_on_screen() {
    let (mut groups, [a, b, c, d]) = groups();
    let window = WindowId(100);
    assert_eq!(groups.route(window, &PlatformEvent::RedrawRequested), [a]);
    groups.show(b);
    assert_eq!(groups.route(window, &PlatformEvent::RedrawRequested), [b]);
    assert!(groups.is_shown(b) && !groups.is_shown(a) && groups.is_shown(d));
    let look = PlatformEvent::SystemAppearanceChanged(platform_api::SystemAppearance::Dark);
    assert_eq!(groups.route(window, &look), [a, b, c]);
    assert!(groups.route(WindowId(300), &look).is_empty(), "no such window");
}

/// A wake is for the project whose work it is; one for the whole app, or for the window
/// itself, for all.
#[test]
fn a_wake_goes_to_the_project_whose_work_it_is() {
    let mut groups = Groups::default();
    let first = groups.open(fake::window(100).0);
    let second = groups.add(first.id()).unwrap();
    let window = WindowId(100);
    second.waker()();
    assert_eq!(groups.route(window, &PlatformEvent::Wake), [second.id()]);
    second.app_waker()();
    assert_eq!(groups.route(window, &PlatformEvent::Wake), [first.id(), second.id()]);
    first.waker()();
    assert_eq!(groups.route(window, &PlatformEvent::Wake), [first.id()], "the app's, heard once");
}

/// A project moves with its identity; the window it leaves empty is given back.
#[test]
fn a_project_moves_between_windows() {
    let (mut groups, [a, b, c, d]) = groups();
    let emptied = groups.host(d, a);
    assert_eq!(emptied.map(|w| w.id()), Some(WindowId(200)));
    assert_eq!(seats(&groups, a), [a, b, c, d]);
    assert_eq!(groups.len(), 1);
    assert!(groups.host(b, a).is_none(), "there already");
    // The one on screen gone: the next one is.
    let (new, _) = fake::window(300);
    assert!(groups.detach(a, new).is_none(), "others stay");
    assert_eq!(seats(&groups, b), [b, c, d]);
    assert!(groups.is_shown(b) && groups.is_shown(a));
    groups.place(d, 0);
    assert_eq!(seats(&groups, b), [d, b, c]);
    groups.place(d, 99);
    assert_eq!(seats(&groups, b), [b, c, d], "past the end: last");
}

#[test]
fn the_last_project_leaves_its_window_empty() {
    let (mut groups, [a, b, c, d]) = groups();
    assert_eq!(groups.of(c).and_then(|g| g.neighbour(c)), Some(b), "the last one's: before it");
    assert!(groups.remove(b).is_none());
    assert_eq!(groups.remove(d).map(|w| w.id()), Some(WindowId(200)));
    assert_eq!(seats(&groups, a), [a, c]);
    assert!(groups.remove(d).is_none(), "gone already");
}
