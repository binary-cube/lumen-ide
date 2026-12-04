use super::*;

/// A stamp changes when a watched file changes, and is the same while none does.
#[test]
fn a_stamp_follows_its_files() {
    let scratch = kernel::Scratch::new("browsers-stamp");
    let file = scratch.path().join("list");
    std::fs::write(&file, "a").expect("written");
    let first = stamp_of([file.as_path()]);
    assert_eq!(first, stamp_of([file.as_path()]), "nothing changed");
    std::fs::remove_file(&file).expect("removed");
    assert_ne!(first, stamp_of([file.as_path()]), "gone: another stamp");
}

/// Measured (not a check): this computer's browsers, as its finder finds them, and the time.
#[test]
#[ignore = "reads this computer's applications: cargo test -p browsers-system found_here -- --ignored --nocapture"]
fn found_here() {
    let started = std::time::Instant::now();
    let found = browsers::ordered(finder().installed());
    let took = started.elapsed();
    for b in &found {
        println!("{}{} ({})", if b.default { "* " } else { "  " }, b.name, b.id);
    }
    println!("{} browsers in {took:?}, stamp {}", found.len(), finder().stamp());
}
