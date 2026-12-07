use code_intelligence::servers::Engine;

use super::*;

#[test]
fn engine_entries_are_read_and_written() {
    assert_eq!(
        parse_engine("typescript=built-in"),
        Some(("typescript".into(), Choice { engine: Engine::BuiltIn, server: None }))
    );
    assert_eq!(
        parse_engine("tsx=server:mine"),
        Some(("tsx".into(), Choice { engine: Engine::Server, server: Some("mine".into()) }))
    );
    assert_eq!(
        parse_engine("js=both"),
        Some(("js".into(), Choice { engine: Engine::Both, server: None }))
    );
    for bad in ["typescript", "=server", "x=lsp", "x=built-in:mine", "x=server:"] {
        assert_eq!(parse_engine(bad), None, "{bad}");
    }
    for entry in ["typescript=built-in", "tsx=server:mine", "js=both:other"] {
        let (language, choice) = parse_engine(entry).unwrap();
        assert_eq!(engine_entry(&language, &choice), entry);
    }
}

#[test]
fn a_language_not_listed_has_its_server() {
    let config = Config {
        engines: vec![("css".into(), Choice { engine: Engine::BuiltIn, server: None })],
        ..Config::default()
    };
    assert_eq!(config.choice("typescript"), Choice::default());
    assert_eq!(config.choice("typescript").engine, Engine::Server);
    assert_eq!(config.choice("css").engine, Engine::BuiltIn);
}

#[test]
fn the_defaults() {
    assert_eq!(IDLE_MINUTES.default_value(), 2);
    assert_eq!(MAX_MEMORY.default_value(), 3072);
    assert!(!TRACE.default_value());
    assert!(ENGINES.default_value().is_empty());
    assert!(!IDLE_MINUTES.accepts(&7));
    assert!(!MAX_MEMORY.accepts(&100));
    assert!(!ENGINES.accepts(&vec!["x=nope".into()]));
}

/// Pins let go in any order: the newest one still held is in force; the settings from
/// before the first come back only when the last goes (one test's pin never undoes another's
/// still held).
#[test]
fn pins_give_the_settings_back_after_the_last() {
    let mut pins = Pins { held: Vec::new(), next: 0, before: None };
    let memory = |max_memory| Config { max_memory, ..Config::default() };
    let a = pins.take((memory(2), || memory(1)));
    let b = pins.take((memory(3), || memory(9)));
    assert_eq!(pins.let_go(b).map(|c| c.max_memory), Some(2), "the outer one's again");
    let c = pins.take((memory(4), || memory(9)));
    assert!(pins.let_go(a).is_none(), "an older one: the newest stays");
    assert_eq!(pins.let_go(c).map(|c| c.max_memory), Some(1), "the first's settings");
    assert!(pins.let_go(c).is_none(), "let go once");
    assert!(pins.held.is_empty());
}
