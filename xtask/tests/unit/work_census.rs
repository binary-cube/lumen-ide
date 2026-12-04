use super::*;

fn source(path: &str, text: &str) -> Source {
    Source { path: path.into(), text: text.into() }
}

fn counted(census: &Census, measure: &str, layer: &str) -> usize {
    census.counts.get(measure).and_then(|b| b.get(layer)).copied().unwrap_or(0)
}

/// Each measure counts its own shape in the code, by layer.
#[test]
fn each_measure_counts_its_shape_by_layer() {
    let text = r#"
let t = std::thread::Builder::new().name("x".into()).spawn(job);
std::thread::spawn(job);
kernel::work::run("indexer", job);
work::run("git-status", job);
let pool = Pool::new("p", 2);
let (tx, rx) = std::sync::mpsc::channel();
while let Ok(m) = rx.try_recv() {}
let state: Arc<Mutex<State>> = Default::default();
type Wake = Arc<dyn Fn() + Send + Sync>;
std::thread::sleep(QUIET);
kernel::probe::count("x", "y", 1);
let later = work::Later::run(DELAY, job);
"#;
    let census = take(&[
        source("modules/a/b/src/lib.rs", text),
        source("infra/c/d/src/lib.rs", "std::thread::spawn(f);"),
    ]);
    assert_eq!(counted(&census, "raw threads (Builder / spawn / scope)", "modules"), 2);
    assert_eq!(counted(&census, "raw threads (Builder / spawn / scope)", "infra"), 1);
    assert_eq!(counted(&census, "work::run calls", "modules"), 2);
    assert_eq!(counted(&census, "Pool::new", "modules"), 1);
    assert_eq!(counted(&census, "channels (mpsc / sync_channel)", "modules"), 1);
    assert_eq!(counted(&census, "try_recv", "modules"), 1);
    assert_eq!(counted(&census, "Arc<Mutex / RwLock>", "modules"), 1);
    assert_eq!(counted(&census, "waker type spelled", "modules"), 1);
    assert_eq!(counted(&census, "waker aliases (type Wake / Waker)", "modules"), 1);
    assert_eq!(counted(&census, "thread::sleep", "modules"), 1);
    assert_eq!(counted(&census, "probes (kernel::probe)", "modules"), 1);
    assert_eq!(counted(&census, "work::Later", "modules"), 1);
    assert_eq!(census.pool_names, ["git-status".to_owned(), "indexer".to_owned()].into());
}

/// Comments, test files and a file's test module aren't counted; a `fn sleep` isn't a sleep.
#[test]
fn tests_comments_and_declarations_are_left_out() {
    let census = take(&[
        source(
            "modules/a/b/src/lib.rs",
            "// std::thread::spawn(f);\nfn sleep(d: Duration) {}\n#[cfg(test)]\nmod tests {\n std::thread::spawn(f);\n}\n",
        ),
        source("modules/a/b/tests/unit/lib.rs", "std::thread::spawn(f);"),
    ]);
    assert!(census.counts.is_empty(), "{:?}", census.counts);
}

/// The table has a column per layer and the total.
#[test]
fn the_table_totals_each_measure() {
    let census = take(&[
        source("modules/a/src/x.rs", "rx.try_recv();"),
        source("infra/b/src/y.rs", "rx.try_recv();"),
    ]);
    let table = table(&census);
    assert!(table.starts_with("| measure | infra | modules | total |"), "{table}");
    assert!(table.contains("| try_recv | 1 | 1 | 2 |"), "{table}");
}
