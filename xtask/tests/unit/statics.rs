use super::*;

fn source(path: &str, text: &str) -> Source {
    Source { path: path.into(), text: text.into() }
}

#[test]
fn shared_statics_are_found_and_marked_ones_allowed() {
    let text = "static A: Mutex<u8> = Mutex::new(0);\n\
                // process-wide: the log's sink, one for the app.\n\
                pub static B: std::sync::LazyLock<u8> = LazyLock::new(|| 1);\n\
                static C: &str = \"text\";\n\
                pub(crate) static D: AtomicU64 = AtomicU64::new(0);\n";
    let found = statics(&source("m/src/a.rs", text));
    assert_eq!(
        found,
        [
            ("m/src/a.rs A".to_owned(), false),
            ("m/src/a.rs B".to_owned(), true),
            ("m/src/a.rs D".to_owned(), false),
        ]
    );
}

#[test]
fn the_list_only_shrinks() {
    let sources = [source("m/src/a.rs", "static A: Mutex<u8> = Mutex::new(0);\n")];
    let listed = read_listed("# before\nm/src/a.rs A\n");
    assert!(violations(&sources, &listed).is_empty());
    let new = [source(
        "m/src/a.rs",
        "static A: Mutex<u8> = Mutex::new(0);\nstatic N: OnceLock<u8> = OnceLock::new();\n",
    )];
    assert_eq!(violations(&new, &listed).len(), 1, "a new one");
    let gone = [source("m/src/a.rs", "")];
    assert_eq!(violations(&gone, &listed).len(), 1, "taken off the list");
}

#[test]
fn a_thread_local_is_each_thread_s_own() {
    let text = "#[cfg(test)]\nthread_local! {\n    static A: RwLock<u8> = const { RwLock::new(0) };\n}\nstatic B: Mutex<u8> = Mutex::new(0);\n";
    let found = statics(&source("m/src/a.rs", text));
    assert_eq!(found, [("m/src/a.rs B".to_owned(), false)]);
}

/// Shared state behind a struct or an array of its own, and a bare `Condvar`, are found
/// too; a comment that only mentions the words isn't the mark; `std::thread_local!` is each
/// thread's.
#[test]
fn wrapped_statics_are_found_and_the_mark_said_first() {
    let text = "\
static SLOT: Shared = Shared { slot: Mutex::new(0), changed: Condvar::new() };
static WAKE: Condvar = Condvar::new();
static LIVE: [Slot; 4] = [const { Slot(AtomicIsize::new(0)) }; 4];
// not process-wide: a mistake
static SAID: Mutex<u8> = Mutex::new(0);
std::thread_local! {
    static OWN: Cell<u8> = Cell::new(0);
}
";
    let found = statics(&source("kernel/src/a.rs", text));
    let names: Vec<&str> = found.iter().map(|(k, _)| k.rsplit(' ').next().unwrap()).collect();
    assert_eq!(names, ["SLOT", "WAKE", "LIVE", "SAID"], "{found:?}");
    assert!(found.iter().all(|(_, marked)| !marked), "none marked: {found:?}");
}
