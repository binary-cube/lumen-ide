//! A server's description read and checked: the fields, the refusals, the language ids, the
//! files it hears about, what differs on an OS.

use std::path::Path;

use serde_json::json;

use super::*;
use crate::servers::samples::{JSON, PER_OS, VTSLS};

#[test]
fn servers_are_read_from_toml() {
    let servers = parse(VTSLS, "lang.javascript").unwrap();
    assert_eq!(servers.len(), 2);
    let vtsls = &servers[0];
    assert_eq!(vtsls.name, "vtsls");
    assert_eq!(vtsls.origin, "lang.javascript");
    assert_eq!(vtsls.languages, ["javascript", "typescript", "tsx"]);
    assert_eq!(
        vtsls.settings,
        json!({"typescript": {"tsserver": {"maxTsServerMemory": "${max-memory}", "log": "off"}}})
    );
    assert_eq!(vtsls.initialization_options, json!(null));
    assert!(!vtsls.fallback);
    assert!(servers[1].fallback);
}

#[test]
fn bad_descriptions_are_refused() {
    assert!(parse("[[language-servers]]\nname = \"x\"\nlanguages = [\"a\"]", "m").is_err());
    assert!(
        parse("[[language-servers]]\nname = \"\"\ncommand = \"x\"\nlanguages = [\"a\"]", "m")
            .is_err()
    );
    assert!(
        parse("[[language-servers]]\nname = \"x\"\ncommand = \"x\"\nlanguages = []", "m").is_err()
    );
    assert!(
        parse(
            "[[language-servers]]\nname = \"x\"\ncommand = \"x\"\nlanguages = [\"a\"]\nunknown = 1",
            "m"
        )
        .is_err()
    );
    assert_eq!(parse("", "m").unwrap(), Vec::new());
}

#[test]
fn language_ids_follow_the_extension_then_the_language() {
    let vtsls = &parse(VTSLS, "m").unwrap()[0];
    assert_eq!(vtsls.language_id("tsx", Path::new("a.tsx")), "typescriptreact");
    assert_eq!(vtsls.language_id("javascript", Path::new("a.jsx")), "javascriptreact");
    assert_eq!(vtsls.language_id("javascript", Path::new("a.mjs")), "javascript");
}

#[test]
fn watched_files_follow_the_patterns() {
    let vtsls = &parse(VTSLS, "m").unwrap()[0];
    assert!(vtsls.watches("src/app/main.ts"));
    assert!(vtsls.watches("main.tsx"));
    assert!(vtsls.watches("packages/a/tsconfig.json"));
    assert!(!vtsls.watches("src/main.rs"));
    assert!(!vtsls.watches("README.md"));
}

#[test]
fn globs() {
    assert!(glob("**/*.ts", "a.ts"));
    assert!(glob("**/*.ts", "a/b/c.ts"));
    assert!(!glob("*.ts", "a/b.ts"));
    assert!(glob("src/**", "src/a/b"));
    assert!(glob("a?c", "abc"));
    assert!(!glob("a?c", "a/c"));
    assert!(glob("**/{package,tsconfig}.json", "x/tsconfig.json"));
    assert!(!glob("**/{package,tsconfig}.json", "x/jsconfig.json"));
}

#[test]
fn file_names_choose_the_language_id_before_the_extension() {
    let json = &parse(JSON, "m").unwrap()[0];
    assert_eq!(json.language_id("json", Path::new("/p/tsconfig.json")), "jsonc");
    assert_eq!(json.language_id("json", Path::new("/p/tsconfig.base.json")), "jsonc");
    assert_eq!(json.language_id("json", Path::new("/p/.babelrc")), "jsonc");
    assert_eq!(json.language_id("json", Path::new("/p/a.jsonc")), "jsonc");
    assert_eq!(json.language_id("json", Path::new("/p/package.json")), "json");
    // Only the name is matched, not its folders.
    assert_eq!(json.language_id("json", Path::new("/tsconfig.d/package.json")), "json");
}

#[test]
fn what_the_built_in_engine_keeps_is_named() {
    assert_eq!(parse(JSON, "m").unwrap()[0].built_in, ["diagnostics"]);
    assert!(parse(VTSLS, "m").unwrap().iter().all(|s| s.built_in.is_empty()));
    let unknown = "[[language-servers]]\nname = \"x\"\ncommand = \"x\"\nlanguages = [\"a\"]\nbuilt-in = [\"hover\"]";
    assert!(parse(unknown, "m").unwrap_err().contains("hover"));
}

#[test]
fn what_differs_on_an_os_is_applied_when_read() {
    let unix = &parse_for(PER_OS, "m", "macos").unwrap()[0];
    assert_eq!(unix.default_engine(), super::super::Engine::Server);
    assert_eq!(unix.transport, Transport::Stdio);
    assert_eq!(unix.args, ["${server}/s.phar", "serve"]);
    let windows = &parse_for(PER_OS, "m", "windows").unwrap()[0];
    assert_eq!(windows.default_engine(), super::super::Engine::BuiltIn);
    assert_eq!(windows.transport, Transport::Tcp);
    assert_eq!(windows.args[2], "--address=127.0.0.1:${port}");
    // An unknown OS or engine is said.
    let bad_os = PER_OS.replace("os.windows", "os.amiga");
    assert!(parse_for(&bad_os, "m", "linux").unwrap_err().contains("amiga"));
    let bad_engine = PER_OS.replace("\"built-in\"", "\"lsp\"");
    assert!(parse_for(&bad_engine, "m", "linux").unwrap_err().contains("lsp"));
}
