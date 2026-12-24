use super::*;

/// A browser installed is offered, wherever the system keeps it; a terminal taking links and a
/// tool's own copy in a cache aren't, unless the user made one the default.
#[test]
fn only_browsers_a_person_uses_are_offered() {
    let installed = Path::new("/Applications/Browser.app");
    let system = Path::new("/System/Volumes/Preboot/Cryptexes/App/System/Applications/B.app");
    assert!(
        offered(installed, AppFacts { browses: true, default: false })
            && offered(system, AppFacts { browses: true, default: false })
    );
    assert!(!offered(Path::new("/Applications/Terminal.app"), AppFacts::default()));
    for copy in ["/Users/me/.cache/tests/Browser.app", "/Users/me/Library/Caches/t/Browser.app"] {
        assert!(!offered(Path::new(copy), AppFacts { browses: true, default: false }), "{copy}");
        assert!(
            offered(Path::new(copy), AppFacts { browses: true, default: true }),
            "the default: the user's choice"
        );
    }
    assert!(offered(
        Path::new("/Applications/Terminal.app"),
        AppFacts { browses: false, default: true }
    ));
}
