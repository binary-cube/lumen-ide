//! Servers described for tests (this crate's and the client's, with the `samples` feature):
//! the same descriptions in one place, never copied.

/// A bundled server on the app's Node (vtsls), and a fallback found in PATH.
pub const VTSLS: &str = r#"
[[language-servers]]
name = "vtsls"
languages = ["javascript", "typescript", "tsx"]
bundle = "vtsls"
command = "${node}"
args = ["${server}/bin/vtsls.js", "--stdio"]
env = { NODE_OPTIONS = "--max-old-space-size=${max-memory}" }
file-patterns = ["**/*.{js,ts,tsx}", "**/tsconfig.json"]
language-ids = { tsx = "typescriptreact" }
extension-language-ids = { jsx = "javascriptreact" }

[language-servers.settings.typescript.tsserver]
maxTsServerMemory = "${max-memory}"
log = "off"

[[language-servers]]
name = "typescript-language-server"
languages = ["typescript"]
command = "typescript-language-server"
args = ["--stdio"]
fallback = true
"#;

/// A server whose language ids follow the file's name (`tsconfig*.json` is JSON with
/// comments).
pub const JSON: &str = r#"
[[language-servers]]
name = "json"
languages = ["json"]
bundle = "web"
command = "${node}"
built-in = ["diagnostics"]
extension-language-ids = { jsonc = "jsonc" }
file-language-ids = { "tsconfig*.json" = "jsonc", ".babelrc" = "jsonc" }
contents = { "https://json.schemastore.org/" = "${server}/schemas" }
"#;

/// A server described differently on Windows (its engine, its transport, its arguments).
pub const PER_OS: &str = r#"
[[language-servers]]
name = "phpish"
languages = ["php"]
bundle = "phpish"
command = "${php}"
args = ["${server}/s.phar", "serve"]

[language-servers.os.windows]
default-engine = "built-in"
transport = "tcp"
args = ["${server}/s.phar", "serve", "--address=127.0.0.1:${port}"]
"#;
