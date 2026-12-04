use super::*;

use crate::fakes::Memory;

fn matcher(pattern: &str, word: bool) -> Matcher {
    let query = document::SearchQuery {
        pattern: pattern.into(),
        whole_word: word,
        case_sensitive: true,
        regex: false,
    };
    Matcher::new(&query).unwrap().unwrap()
}

/// Runs a search to its end: the lines found, and whether it stopped at its limit.
fn found(project: Arc<dyn ProjectQueries>, matcher: Matcher, files: Files) -> (Vec<Found>, bool) {
    let mut all = Vec::new();
    let stop = Arc::default();
    let capped = Scan { queries: project, matcher, files, stop }.run(|lines| {
        all.extend(lines);
        true
    });
    (all, capped.expect("run to its end"))
}

fn project() -> Arc<dyn ProjectQueries> {
    Arc::new(Memory(vec![
        ("src/Cart.php", "<?php\nclass Cart {}\n$cart = new Cart();\n".into()),
        ("lib/Cart.php", "Cart\n".into()),
        ("README", "no carts here\n".into()),
    ]))
}

/// Every line with an occurrence, file by file, as the options say; in a folder, only its
/// files.
#[test]
fn every_occurrence_is_found_in_the_folder() {
    let (lines, capped) = found(project(), matcher("Cart", true), Files::default());
    let places: Vec<(&str, u32)> = lines.iter().map(|f| (f.path.as_str(), f.line.line)).collect();
    assert_eq!(places, [("src/Cart.php", 1), ("src/Cart.php", 2), ("lib/Cart.php", 0)]);
    assert!(!capped);
    let src = Files { under: Some("src".into()), ..Files::default() };
    assert!(
        found(project(), matcher("Cart", true), src).0.iter().all(|f| f.path.starts_with("src/"))
    );
    // A mask: only its files (the others aren't even read).
    let mask = Files { mask: workspace::FileMask::parse("!lib/**"), ..Files::default() };
    assert!(
        found(project(), matcher("Cart", true), mask).0.iter().all(|f| f.path.starts_with("src/"))
    );
}

/// Past the limit, it stops and says there are more.
#[test]
fn it_stops_at_its_limit() {
    let many = "x ".repeat(LIMIT + 10);
    let project: Arc<dyn ProjectQueries> = Arc::new(Memory(vec![("a.txt", many)]));
    let (lines, capped) = found(project, matcher("x", true), Files::default());
    assert_eq!(lines.iter().map(|f| f.line.ranges.len()).sum::<usize>(), LIMIT);
    assert!(capped);
}

/// What's found, as a refactoring's plan: each occurrence at its place in its file (the
/// bytes it was, checked before writing), replaced — a regular expression's groups filled in.
#[test]
fn what_s_found_becomes_a_plan_replacing_it() {
    let text = "<?php\n$cart = new Cart();\n";
    let query = document::SearchQuery {
        pattern: r"new (\w+)".into(),
        regex: true,
        case_sensitive: true,
        whole_word: false,
    };
    let matcher = Matcher::new(&query).unwrap().unwrap();
    let found: Vec<Found> = matcher
        .lines_matching(text, 10)
        .into_iter()
        .map(|line| Found { path: "src/a.php".into(), line })
        .collect();
    let root = Path::new("/p");
    let replace = Replace { found: &found, matcher: &matcher, with: "make($1)", regex: true, root };
    let plan = replace_plan(&replace);
    assert_eq!(plan.files.len(), 1);
    assert_eq!(plan.files[0].path, Path::new("/p/src/a.php"));
    let o = &plan.files[0].occurrences[0];
    assert_eq!(&text[o.range.clone()], "new Cart");
    assert_eq!((o.original.as_str(), o.replacement.as_str()), ("new Cart", "make(Cart)"));
    assert!(o.chosen && o.line == 1);
}
