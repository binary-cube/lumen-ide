//! A server described as data, as the language modules bring it ([`super::ServerData`]) and
//! the user writes it: read and checked here, so whoever describes one checks it with the
//! same rules (its module's tests, the app's check of every contribution). Starting it is
//! the client's (`lsp_client::spec`).
//!
//! A language module's `language-servers.toml` (or the user's, in the config folder) holds one
//! `[[language-servers]]` table per server —
//!
//! ```toml
//! [[language-servers]]
//! name = "vtsls"                      # shown, and what it's known by
//! languages = ["typescript", "tsx"]   # the languages (their ids) it serves
//! bundle = "vtsls"                    # its folder in the app's `lsp/servers/` (`${server}`)
//! command = "${node}"                 # relative to `lsp/`, absolute, or a program in PATH
//! args = ["${server}/node_modules/@vtsls/language-server/bin/vtsls.js", "--stdio"]
//! env = { NODE_ENV = "production" }
//! root-markers = ["tsconfig.json", "package.json"]
//! file-patterns = ["**/*.{ts,tsx}", "**/tsconfig.json"]   # disk changes it hears
//! language-ids = { tsx = "typescriptreact" }               # LSP's ids, when not ours
//! extension-language-ids = { jsx = "javascriptreact" }
//! file-language-ids = { "tsconfig*.json" = "jsonc" }       # by the file's name (a glob)
//! fallback = false                     # true: only when the one before can't start
//! built-in = ["deprecated", "rename"]  # what the built-in engine keeps answering
//! contents = { "https://json.schemastore.org/" = "${server}/schemas/schemastore" }
//! completion-kinds = { property = "attribute" }  # LSP's kind (by name) shown as ours
//! on-initialized = ["yaml/registerContentRequest"]  # notifications sent once it's ready
//! default-engine = "built-in"          # what answers its languages by default (`server`)
//! transport = "tcp"                    # stdio (default), or a local port (`${port}`)
//! secret-options = { licenceKey = "intelephense-licence" }  # options from the keychain
//! show-messages = true                 # its `window/showMessage` as notifications
//! [language-servers.install]           # not bundled: installed by the user (see below)
//! npm = "intelephense"
//! version = "1.18.5"
//! integrity = "sha512-…"
//! [language-servers.initialization-options]
//! [language-servers.settings]          # `workspace/configuration`, by section
//! [language-servers.os.windows]        # what differs on an OS (`windows`, `macos`, `linux`):
//! default-engine = "built-in"          #   its default engine, transport, arguments
//! ```
//!
//! In `command`, `args`, `env`, the options and the settings, `${node}` is the app's own
//! Node (its program), `${php}` the app's own PHP (its program), `${server}` the server's bundled folder (`${server-uri}` the same as a
//! `file://` URI: a bundled schema given by URL), `${lsp}` the app's `lsp/`,
//! `${root}` the project's root, `${data}` the server's own folder in the app's data folder
//! (for every project: what it keeps across them — intelephense's licence activation),
//! `${cache}` the server's own folder in the project's data
//! folder (`<root>/<project dir>/lsp/<name>`, made when it starts: what it writes — its
//! log, its generated definitions — never in the app's read-only bundle nor in the
//! project's own files) and `${max-memory}` the memory limit chosen (MB; a value that is
//! only it becomes a number).
//!
//! With `transport = "tcp"` the server listens on a local port the client chose (free when it
//! starts, `127.0.0.1`), named by `${port}` in its arguments, and the client connects to it:
//! for servers that can't speak over pipes on an OS (PHP on Windows can't `select` on them).
//!
//! `default-engine` is what answers the server's languages until the user chooses (a server
//! that doesn't work well on an OS stays the built-in engine's there, still selectable).
//!
//! A program named without an extension is found with `.exe` on Windows
//! (`${server}/bin/clangd` is `clangd.exe` there).
//!
//! `contents` answers what the server asks the client for by URL (`vscode/content`: the
//! JSON server's schemas, which it is told never to download): a URL starting with a key is
//! the file named by the rest of it in the folder the key names; any other is refused.
//!
//! `install` describes a server that isn't bundled (its licence forbids it: intelephense) and
//! that the user installs from the settings: npm's package `npm` at `version`, its tarball
//! checked against `integrity` (the registry's SHA-512) — or found where it's installed
//! already (`program` in PATH, npm's global folder). `${server}` is then the package's
//! folder; until it's installed, the server isn't offered and doesn't start.
//!
//! `secret-options` names initialization options given from the app's secrets (a licence
//! key in the keychain, by its id): read on the server's thread when it starts, never in a
//! settings file, never in its log.
//!
//! `on-initialized` names notifications (without parameters) sent once the server is
//! initialized: what a server waits for before it uses something of the client's
//! (yaml-language-server asks for its schemas with `vscode/content` only after
//! `yaml/registerContentRequest`).

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

/// A server's description.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ServerSpec {
    pub name: String,
    pub languages: Vec<String>,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub root_markers: Vec<String>,
    #[serde(default, deserialize_with = "json")]
    pub initialization_options: Value,
    #[serde(default, deserialize_with = "json")]
    pub settings: Value,
    /// Where it's told what the user excluded from the project.
    #[serde(default)]
    pub excluded_paths: Option<ExcludedPaths>,
    #[serde(default)]
    pub file_patterns: Vec<String>,
    #[serde(default)]
    pub language_ids: BTreeMap<String, String>,
    #[serde(default)]
    pub extension_language_ids: BTreeMap<String, String>,
    /// LSP's ids by the file's name (a glob on the name, before the extension's).
    #[serde(default)]
    pub file_language_ids: BTreeMap<String, String>,
    #[serde(default)]
    pub fallback: bool,
    /// What the built-in engine keeps answering where it's chosen (`diagnostics`: it reports
    /// none of its own; `deprecated`: it doesn't flag deprecations; `rename`: the built-in
    /// engine finds more uses; `completion`: its suggestions join the server's) — see
    /// `super::Kept`.
    #[serde(default)]
    pub built_in: Vec<String>,
    /// What it may ask for by URL (`vscode/content`): a URL prefix, the folder it's read from.
    #[serde(default)]
    pub contents: BTreeMap<String, String>,
    /// LSP's completion kinds (by name: `property`, `value`…) shown as ours (`attribute`,
    /// `tag`…) — see [`super::kinds::CompletionKinds`].
    #[serde(default)]
    pub completion_kinds: BTreeMap<String, String>,
    /// Notifications (without parameters) sent once it's initialized.
    #[serde(default)]
    pub on_initialized: Vec<String>,
    #[serde(default)]
    pub bundle: Option<String>,
    /// What answers its languages by default (`server`, `built-in`, `both`; none: `server`).
    #[serde(default)]
    pub default_engine: Option<String>,
    /// How the client talks to it.
    #[serde(default)]
    pub transport: Transport,
    /// What differs on an OS (`windows`, `macos`, `linux`): applied when it's read.
    #[serde(default)]
    pub os: BTreeMap<String, OsSpec>,
    /// Not bundled: how the user installs it (and finds it installed).
    #[serde(default)]
    pub install: Option<Install>,
    /// Initialization options given from the app's secrets: the option's key, the secret's id.
    #[serde(default)]
    pub secret_options: BTreeMap<String, String>,
    /// Its `window/showMessage` shown as notifications (its licence asks that none be hidden).
    #[serde(default)]
    pub show_messages: bool,
    /// Where it was described: a module's id, or `user` (the user's own file). Not read.
    #[serde(skip)]
    pub origin: String,
}

/// How the client talks to a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Transport {
    /// Its stdin and stdout.
    #[default]
    Stdio,
    /// A local TCP port it listens on (`${port}` in its arguments), the client connecting.
    Tcp,
}

/// What differs in a server's description on an OS.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct OsSpec {
    #[serde(default)]
    pub default_engine: Option<String>,
    #[serde(default)]
    pub transport: Option<Transport>,
    /// Its arguments there (instead of the description's).
    #[serde(default)]
    pub args: Option<Vec<String>>,
}

/// How a server that isn't bundled is installed: an npm package whose published files are the
/// whole server (no dependencies to install, nothing run), at a pinned version.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Install {
    /// The package's name on registry.npmjs.org.
    pub npm: String,
    pub version: String,
    /// The tarball's `integrity` as the registry gives it (`sha512-<base64>`).
    pub integrity: String,
    /// Its program's name in PATH, where it may be installed already (npm's global `bin`).
    #[serde(default)]
    pub program: Option<String>,
    /// A file the package must have (relative to its folder): what runs.
    pub entry: String,
    /// Where its licence is read (shown before it's installed).
    #[serde(default)]
    pub licence_url: Option<String>,
    /// Its size, as the registry says it (bytes, shown before it's downloaded).
    #[serde(default)]
    pub size: Option<u64>,
}

/// The OSes a description may name (`std::env::consts::OS`'s).
pub const OSES: [&str; 3] = ["windows", "macos", "linux"];

/// A TOML value as JSON (what's sent to the server).
fn json<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
    let value = toml::Value::deserialize(d)?;
    serde_json::to_value(value).map_err(serde::de::Error::custom)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(rename = "language-servers", default)]
    servers: Vec<ServerSpec>,
}

/// The servers a TOML text describes (`origin`: whose it is), as they are on the OS this
/// runs on.
pub fn parse(text: &str, origin: &str) -> Result<Vec<ServerSpec>, String> {
    parse_for(text, origin, std::env::consts::OS)
}

/// The servers a TOML text describes, as they are on `os` (`windows`, `macos`, `linux`).
pub fn parse_for(text: &str, origin: &str, os: &str) -> Result<Vec<ServerSpec>, String> {
    let file: File = toml::from_str(text).map_err(|e| e.message().to_owned())?;
    let mut servers = file.servers;
    for server in &mut servers {
        if server.name.trim().is_empty() || server.command.trim().is_empty() {
            return Err("a server needs a name and a command".into());
        }
        if server.languages.is_empty() {
            return Err(format!("{}: no languages", server.name));
        }
        let kept = super::Kept::NAMES;
        if let Some(unknown) = server.built_in.iter().find(|k| !kept.contains(&k.as_str())) {
            return Err(format!(
                "{}: built-in `{unknown}` isn't one of {}",
                server.name,
                kept.join(", ")
            ));
        }
        super::kinds::CompletionKinds::parse(&server.completion_kinds)
            .map_err(|e| format!("{}: {e}", server.name))?;
        if let Some(unknown) = server.os.keys().find(|o| !OSES.contains(&o.as_str())) {
            return Err(format!(
                "{}: os `{unknown}` isn't one of {}",
                server.name,
                OSES.join(", ")
            ));
        }
        if let Some(install) = &server.install
            && (!install.integrity.starts_with("sha512-") || install.entry.trim().is_empty())
        {
            return Err(format!("{}: install needs a sha512 integrity and an entry", server.name));
        }
        if let Some(own) = server.os.get(os).cloned() {
            server.default_engine = own.default_engine.or(server.default_engine.take());
            server.transport = own.transport.unwrap_or(server.transport);
            if let Some(args) = own.args {
                server.args = args;
            }
        }
        let engines = server.os.values().filter_map(|o| o.default_engine.as_deref());
        if let Some(bad) = server
            .default_engine
            .as_deref()
            .into_iter()
            .chain(engines)
            .find(|e| super::Engine::from_id(e).is_none())
        {
            return Err(format!(
                "{}: default-engine `{bad}` isn't server, built-in or both",
                server.name
            ));
        }
        server.origin = origin.to_owned();
    }
    Ok(servers)
}

impl ServerSpec {
    /// The id LSP knows file `path`'s language by (ours: `language`).
    pub fn language_id(&self, language: &str, path: &Path) -> String {
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        self.file_language_ids
            .iter()
            .find(|(pattern, _)| glob(pattern, name))
            .map(|(_, id)| id)
            .or_else(|| self.extension_language_ids.get(extension))
            .or_else(|| self.language_ids.get(language))
            .cloned()
            .unwrap_or_else(|| language.to_owned())
    }

    /// What answers its languages until the user chooses.
    pub fn default_engine(&self) -> super::Engine {
        self.default_engine.as_deref().and_then(super::Engine::from_id).unwrap_or_default()
    }

    /// Whether the server hears about a change of `relative` (a path relative to its root,
    /// `/`-separated) on disk.
    pub fn watches(&self, relative: &str) -> bool {
        self.file_patterns.iter().any(|p| glob(p, relative))
    }
}

/// How a server is told what to leave out of the project: a list, in its configuration, of
/// `pattern` with `{path}` replaced by each path excluded.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct ExcludedPaths {
    /// The list's place in its settings (`intelephense.files.exclude`, by dots).
    #[serde(default)]
    pub setting: Option<String>,
    /// The list's key in its initialization options (whole, dots and all).
    #[serde(default)]
    pub option: Option<String>,
    pub pattern: String,
}

impl ServerSpec {
    /// Whether its program or arguments name placeholder `name` (`node`: it runs on Node).
    pub fn uses(&self, name: &str) -> bool {
        let needle = format!("${{{name}}}");
        self.command.contains(&needle) || self.args.iter().any(|a| a.contains(&needle))
    }
}

/// Whether `path` (`/`-separated) matches glob `pattern`: `**/` any folders (none too),
/// `*` any characters but `/`, `?` one, `{a,b}` either.
pub fn glob(pattern: &str, path: &str) -> bool {
    if let Some(open) = pattern.find('{')
        && let Some(close) = pattern[open..].find('}').map(|c| c + open)
    {
        let (head, tail) = (&pattern[..open], &pattern[close + 1..]);
        return pattern[open + 1..close]
            .split(',')
            .any(|alt| glob(&format!("{head}{alt}{tail}"), path));
    }
    matches(pattern.as_bytes(), path.as_bytes())
}

fn matches(p: &[u8], s: &[u8]) -> bool {
    if p.starts_with(b"**/") {
        let rest = &p[3..];
        // No folder, or after any `/`.
        return matches(rest, s)
            || s.iter().enumerate().any(|(i, &c)| c == b'/' && matches(rest, &s[i + 1..]));
    }
    if p == b"**" {
        return true;
    }
    match (p.first(), s.first()) {
        (None, None) => true,
        (Some(b'*'), _) => {
            matches(&p[1..], s) || (s.first().is_some_and(|&c| c != b'/') && matches(p, &s[1..]))
        }
        (Some(b'?'), Some(&c)) => c != b'/' && matches(&p[1..], &s[1..]),
        (Some(a), Some(b)) => a == b && matches(&p[1..], &s[1..]),
        _ => false,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/servers/described.rs"]
mod tests;
