use super::*;

fn source(path: &str, text: &str) -> Source {
    Source { path: path.into(), text: text.into() }
}

fn rule(name: &str) -> &'static Rule {
    RULES.iter().find(|r| r.name == name).expect("a rule")
}

/// A thread made outside the kernel is counted unless a comment above says why; the
/// kernel's and the tests' are never.
#[test]
fn a_thread_of_its_own_says_why() {
    let threads = rule("a thread of its own");
    let found = sites(
        threads,
        &[
            source("infra/a/b/src/lib.rs", "let t = std::thread::Builder::new().name(n).spawn(f);"),
            source(
                "infra/a/c/src/lib.rs",
                "// own thread: reads the pipe while it lives.\n#[allow(clippy::disallowed_methods)]\nstd::thread::spawn(f);",
            ),
            source("kernel/src/work.rs", "std::thread::Builder::new().spawn(f);"),
            source("infra/a/b/tests/unit/lib.rs", "std::thread::spawn(f);"),
        ],
    );
    assert_eq!(found, [("infra/a/b/src/lib.rs".to_owned(), 1)].into());
}

/// A module's sleep is counted (no mark makes it allowed); elsewhere, or a `fn sleep`, not.
#[test]
fn a_module_s_thread_doesn_t_sleep() {
    let sleeps = rule("a module's thread asleep");
    let found = sites(
        sleeps,
        &[
            source(
                "modules/x/y/src/lib.rs",
                "std::thread::sleep(QUIET);\nfn sleep(d: Duration) {}",
            ),
            source("infra/x/y/src/lib.rs", "std::thread::sleep(QUIET);"),
        ],
    );
    assert_eq!(found, [("modules/x/y/src/lib.rs".to_owned(), 1)].into());
}

/// A module's state shared with workers says why, or it's counted.
#[test]
fn a_module_s_shared_state_says_why() {
    let locks = rule("a module's state shared with workers");
    let found = sites(
        locks,
        &[
            source("modules/x/y/src/a.rs", "state: Arc<Mutex<State>>,"),
            source(
                "modules/x/y/src/b.rs",
                "// shared with workers: the queue they fill.\nqueue: Arc<RwLock<Vec<u8>>>,",
            ),
        ],
    );
    assert_eq!(found, [("modules/x/y/src/a.rs".to_owned(), 1)].into());
}

/// Against the list: one more than listed is told, as is one fewer (the list follows it
/// down); as many as listed, nothing.
#[test]
fn the_list_only_shrinks() {
    let threads = rule("a thread of its own");
    let two = source("infra/a/b/src/lib.rs", "std::thread::spawn(f);\nstd::thread::spawn(g);");
    let listed = read_listed("# before\ninfra/a/b/src/lib.rs 2\n");
    assert!(warnings(threads, std::slice::from_ref(&two), &listed).is_empty());
    let one = read_listed("infra/a/b/src/lib.rs 1\n");
    assert!(
        warnings(threads, std::slice::from_ref(&two), &one)[0]
            .contains("1 a thread of its own more")
    );
    let three = read_listed("infra/a/b/src/lib.rs 3\n");
    assert!(warnings(threads, &[two], &three)[0].contains("write 2"));
}

/// A module's channel is counted unless a comment above says it's a stream or a reply that
/// may be refused; elsewhere, not.
#[test]
fn a_module_s_channel_is_a_stream_that_says_so() {
    let channels = rule("a module's channel");
    let found = sites(
        channels,
        &[
            source("modules/x/y/src/view.rs", "let (tx, rx) = std::sync::mpsc::channel();"),
            source(
                "modules/x/y/src/feed.rs",
                "// a stream: the lines as they come.\nlet (tx, rx) = std::sync::mpsc::channel();",
            ),
            source(
                "modules/x/y/src/ask.rs",
                "// a reply: dropped unanswered if the user says no.\nlet (tx, rx) = mpsc::channel();",
            ),
            source("infra/a/b/src/lib.rs", "let (tx, rx) = std::sync::mpsc::channel();"),
        ],
    );
    assert_eq!(found, [("modules/x/y/src/view.rs".to_owned(), 1)].into());
}

/// A module's own waker type is counted, however it's made visible; `kernel::Wake` isn't.
#[test]
fn a_module_has_no_waker_type_of_its_own() {
    let aliases = rule("a module's own waker type");
    let found = sites(
        aliases,
        &[
            source(
                "modules/x/y/src/lib.rs",
                "type Wake = Arc<dyn Fn() + Send + Sync>;\npub(crate) type Waker = Arc<dyn Fn()>;",
            ),
            source("modules/x/y/src/view.rs", "waker: Option<kernel::Wake>,"),
        ],
    );
    assert_eq!(found, [("modules/x/y/src/lib.rs".to_owned(), 2)].into());
}

/// Every way a channel is made counts: through `mpsc::`, imported, passed as a function, a
/// synchronous one; a word that only contains it doesn't.
#[test]
fn every_way_of_making_a_channel_counts() {
    let channels = rule("a module's channel");
    let found = sites(
        channels,
        &[source(
            "modules/x/y/src/lib.rs",
            "let (a, b) = mpsc::channel();\nlet (c, d) = channel::<u8>();\nlet e = slot.get_or_insert_with(channel);\nlet f = mpsc::sync_channel(1);\nlet g = self.channel_count();\nlet h = my_channel();",
        )],
    );
    assert_eq!(found, [("modules/x/y/src/lib.rs".to_owned(), 4)].into());
}

/// A waker type under any name, generic or `pub(super)`, counts.
#[test]
fn a_waker_type_under_any_name_counts() {
    let aliases = rule("a module's own waker type");
    let found = sites(
        aliases,
        &[source(
            "modules/x/y/src/lib.rs",
            "pub type OnConnect = Arc<dyn Fn() + Send + Sync>;\npub(super) type Wake<T> = T;\ntype Rows = Vec<Row>;",
        )],
    );
    assert_eq!(found, [("modules/x/y/src/lib.rs".to_owned(), 2)].into());
}
