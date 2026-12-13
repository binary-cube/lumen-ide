use super::*;

/// A browser installed is offered, wherever the system keeps it; a terminal taking links and a
/// tool's own copy in a cache aren't, unless the user made one the default.
#[test]
fn only_browsers_a_person_uses_are_offered() {
    let installed = Path::new("/Applications/Browser.app");
    let system = Path::new("/System/Volumes/Preboot/Cryptexes/App/System/Applications/B.app");
    assert!(offered(installed, (true, false)) && offered(system, (true, false)));
    assert!(!offered(Path::new("/Applications/Terminal.app"), (false, false)));
    for copy in ["/Users/me/.cache/tests/Browser.app", "/Users/me/Library/Caches/t/Browser.app"] {
        assert!(!offered(Path::new(copy), (true, false)), "{copy}");
        assert!(offered(Path::new(copy), (true, true)), "the default: the user's choice");
    }
    assert!(offered(Path::new("/Applications/Terminal.app"), (false, true)));
}
