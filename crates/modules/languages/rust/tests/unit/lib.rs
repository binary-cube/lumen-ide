use super::*;
use document::Document;
use languages::LanguageRegistry;
use std::path::Path;
use syntax_ts::{Grammars, Highlighter, SyntaxConfig, SyntaxSnapshot, parse_document};

const SAMPLE: &str = include_str!("../data/sample.rs");

fn config() -> SyntaxConfig {
    let mut grammars = Grammars::default();
    grammars.register(grammar());
    SyntaxConfig::new(grammars)
}

fn parse(config: &SyntaxConfig, text: &str) -> SyntaxSnapshot {
    let doc = Document::new(text);
    parse_document((config, &LANGUAGE), (&doc.buffer().snapshot(), None), (&[], 0)).unwrap()
}

/// The scope drawn at the start of `needle`'s `nth` occurrence (the last span applied wins).
fn scope_at(config: &SyntaxConfig, text: &str, needle: &str, nth: usize) -> Option<String> {
    let doc = Document::new(text);
    let snapshot = parse_document((config, &LANGUAGE), (&doc.buffer().snapshot(), None), (&[], 0))?;
    let mut spans = Vec::new();
    Highlighter::new().highlight((&snapshot, &doc.buffer().snapshot()), 0..text.len(), &mut spans);
    let at = text.match_indices(needle).nth(nth).unwrap_or_else(|| panic!("{needle}")).0;
    spans
        .iter()
        .rev()
        .find(|sp| sp.range.contains(&at))
        .and_then(|sp| config.scope(sp.scope))
        .map(|(_, name)| name)
}

#[test]
fn queries_compile() {
    let mut g = Grammars::default();
    g.register(grammar());
    assert_eq!(g.validate(), Vec::<String>::new());
}

#[test]
fn files_are_rust_by_their_extension() {
    let mut registry = LanguageRegistry::default();
    registry.register(descriptor());
    for name in ["main.rs", "lib.rs", "build.rs"] {
        assert_eq!(registry.detect(Path::new(name), "").as_str(), "rust", "{name}");
    }
    assert_eq!(descriptor().line_comment, Some("//"));
}

#[test]
fn the_sample_is_highlighted() {
    let (c, s) = (config(), SAMPLE);
    let at = |needle: &str, nth: usize| scope_at(&c, s, needle, nth);
    assert_eq!(at("//! A tiny", 0).as_deref(), Some("comment"));
    assert_eq!(at("/// The most", 0).as_deref(), Some("comment"));
    assert_eq!(at("use std", 0).as_deref(), Some("keyword"));
    assert_eq!(at("pub const", 0).as_deref(), Some("keyword"));
    assert_eq!(at("MAX_ITEMS", 0).as_deref(), Some("constant"));
    assert_eq!(at("usize", 0).as_deref(), Some("type.builtin"));
    assert_eq!(at("16", 0).as_deref(), Some("number"));
    assert_eq!(at("#[derive", 0).as_deref(), Some("attribute"));
    assert_eq!(at("Stack<T> {", 0).as_deref(), Some("type"));
    assert_eq!(at("items:", 0).as_deref(), Some("property"));
    assert_eq!(at("Full", 0).as_deref(), Some("constant"));
    assert_eq!(at("fn push", 0).as_deref(), Some("keyword"));
    assert_eq!(at("push(&mut", 0).as_deref(), Some("function"));
    assert_eq!(at("self, value", 0).as_deref(), Some("variable.builtin"));
    assert_eq!(at("value: T", 0).as_deref(), Some("variable.parameter"));
    assert_eq!(at("len()", 0).as_deref(), Some("function.method"));
    assert_eq!(at("return Err", 0).as_deref(), Some("keyword"));
    assert_eq!(at("'a>", 0).as_deref(), Some("label"));
    assert_eq!(at("default()", 0).as_deref(), Some("function.call"));
    assert_eq!(at("'x'", 0).as_deref(), Some("string"));
    assert_eq!(at("3.5", 0).as_deref(), Some("number"));
    assert_eq!(at("'outer: loop", 0).as_deref(), Some("label"));
    assert_eq!(at("println", 0).as_deref(), Some("function.builtin"));
    assert_eq!(at("\"{ok}", 0).as_deref(), Some("string"));
    assert_eq!(at("\\n", 0).as_deref(), Some("string.escape"));
    assert_eq!(at("sum::", 0).as_deref(), Some("function.method"));
    assert_eq!(at("true", 0).as_deref(), Some("boolean"));
    assert_eq!(at("&&", 0).as_deref(), Some("operator"));
    assert_eq!(at("macro_rules!", 0).as_deref(), Some("keyword"));
    assert_eq!(at("square {", 0).as_deref(), Some("function.builtin"));
}

#[test]
fn items_and_blocks_fold() {
    let c = config();
    let starts: Vec<u32> = parse(&c, SAMPLE).folds().iter().map(|f| f.start_line).collect();
    // The struct, the enum, the impl, `push`'s body, `pop`'s body, `main`'s body.
    for line in [8, 12, 16, 17, 25, 30] {
        assert!(starts.contains(&line), "line {line} in {starts:?}");
    }
}

#[test]
fn new_lines_indent_inside_blocks() {
    let c = config();
    let text = "fn f() {\n    return;\n}\n";
    let doc = Document::new(text);
    let snapshot = parse(&c, text);
    let at = text.find("    return").unwrap();
    let anchor = snapshot.indent_anchor(&doc.buffer().snapshot(), at);
    assert_eq!(anchor.map(|a| a.line), Some(0));
}

/// rust-analyzer is described with the workspace's root (never a crate's Cargo.toml) and
/// within the budgets: two workers, the project's watcher.
#[test]
fn rust_analyzer_is_described_within_the_budgets() {
    let text = include_str!("../../data/language-servers.toml");
    let specs =
        code_intelligence::servers::described::parse(text, "lang.rust").expect("its description");
    let [spec] = specs.as_slice() else { panic!("one server: {specs:?}") };
    assert_eq!(spec.name, "rust-analyzer");
    assert_eq!(spec.languages, ["rust"]);
    assert!(!spec.root_markers.iter().any(|m| m == "Cargo.toml"), "one per workspace");
    assert_eq!(spec.initialization_options["numThreads"], 2);
    assert_eq!(spec.initialization_options["cachePriming"]["numThreads"], 2);
    assert_eq!(spec.initialization_options["files"]["watcher"], "client");
    // Its own watcher off: the sources' changes outside the editor come from ours.
    assert!(spec.file_patterns.iter().any(|p| p == "**/*.rs"));
}
