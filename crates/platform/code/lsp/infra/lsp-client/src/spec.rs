//! Starting a server from its description ([`ServerSpec`], read and checked in the
//! contract's crate, `code_intelligence::servers::described`, which says the format): the
//! placeholders it names, where its program is, what's missing for it, its root.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub use code_intelligence::servers::described::{
    ExcludedPaths, Install, OSES, OsSpec, ServerSpec, Transport, glob, parse, parse_for,
};

/// What the placeholders stand for.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// The app's `lsp/` folder, if it has one.
    pub lsp: Option<PathBuf>,
    /// The bundled Node program.
    pub node: Option<PathBuf>,
    /// The bundled PHP program.
    pub php: Option<PathBuf>,
    /// The server's bundled folder.
    pub server: Option<PathBuf>,
    pub root: PathBuf,
    /// The server's own folder for what it writes (made when it starts).
    pub cache: Option<PathBuf>,
    /// The server's own folder in the app's data folder, for every project (made when it
    /// starts).
    pub data: Option<PathBuf>,
    /// MB.
    pub max_memory: u64,
}

/// Server `name`'s own folder in the data folder of the project at `root`.
pub fn cache_dir(root: &Path, name: &str) -> PathBuf {
    let safe: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' })
        .collect();
    let safe = if safe.trim_matches('.').is_empty() { "server".to_owned() } else { safe };
    kernel::paths::project_data(root).join("lsp").join(safe)
}

/// What a server's description can't be started without.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Missing {
    /// The app has no `lsp/` folder (a build without the servers).
    Bundle,
    /// Its bundled Node isn't there.
    Node,
    /// Its bundled PHP isn't there.
    Php,
    /// Its bundled folder isn't there.
    Server(String),
    /// It isn't bundled and the user hasn't installed it.
    NotInstalled(String),
    /// Its program isn't found (not in the bundle, not absolute, not in PATH).
    Program(String),
}

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bundle => f.write_str("the app's language servers aren't installed"),
            Self::Node => f.write_str("the bundled Node is missing"),
            Self::Php => f.write_str("the bundled PHP is missing"),
            Self::Server(name) => write!(f, "the bundled server {name} is missing"),
            Self::NotInstalled(name) => write!(f, "{name} isn't installed"),
            Self::Program(name) => write!(f, "{name} wasn't found"),
        }
    }
}

/// A server ready to be started: its program, arguments and environment, the placeholders
/// replaced, and its options and settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
    pub initialization_options: Value,
    pub settings: Value,
    /// What it may ask for by URL: a URL prefix and its folder (see [`ServerSpec::contents`]).
    pub contents: Vec<(String, PathBuf)>,
    /// How its completion kinds are shown.
    pub completion_kinds: crate::convert::CompletionKinds,
    /// Its own folder, if its description names it (`${cache}`): made before it starts.
    pub cache: Option<PathBuf>,
    /// Its folder in the app's data folder, if its description names it (`${data}`): made
    /// before it starts.
    pub data: Option<PathBuf>,
    /// Initialization options given from the app's secrets: the option's key, the secret's id.
    pub secret_options: Vec<(String, String)>,
    /// Its `window/showMessage` shown as notifications.
    pub show_messages: bool,
    /// Notifications sent once it's initialized (its description's `on-initialized`).
    pub on_initialized: Vec<String>,
    /// How the client talks to it (with `tcp`, `${port}` is still in `args`: chosen at each
    /// start).
    pub transport: Transport,
}

impl Launch {
    /// This launch, `spec`'s server told to leave `excluded` out (added to what its
    /// description lists).
    pub fn excluding(&self, spec: &ServerSpec, excluded: &[String]) -> Self {
        let mut launch = self.clone();
        let Some(paths) = spec.excluded_paths.as_ref().filter(|_| !excluded.is_empty()) else {
            return launch;
        };
        let patterns = excluded.iter().map(|p| Value::from(paths.pattern.replace("{path}", p)));
        if let Some(key) = &paths.option
            && let Some(options) = launch.initialization_options.as_object_mut()
        {
            let list = options.entry(key.clone()).or_insert_with(|| Value::Array(Vec::new()));
            if let Some(list) = list.as_array_mut() {
                list.extend(patterns.clone());
            }
        }
        if let Some(place) = &paths.setting {
            let mut at = &mut launch.settings;
            for part in place.split('.') {
                if at.is_null() {
                    *at = Value::Object(serde_json::Map::new());
                }
                let Some(next) = at.as_object_mut().map(|o| o.entry(part).or_insert(Value::Null))
                else {
                    return launch;
                };
                at = next;
            }
            if at.is_null() {
                *at = Value::Array(Vec::new());
            }
            if let Some(list) = at.as_array_mut() {
                list.extend(patterns);
            }
        }
        launch
    }
}

/// Starting a described server: what the client adds to its description.
pub trait Launching {
    /// How to start it in `places`, or what's missing for it.
    fn launch(&self, places: &Places) -> Result<Launch, Missing>;
}

impl Launching for ServerSpec {
    fn launch(&self, places: &Places) -> Result<Launch, Missing> {
        let uses = |name: &str| self.uses(name);
        let uses_anywhere = |name: &str| {
            let needle = format!("${{{name}}}");
            uses(name)
                || self.env.values().any(|v| v.contains(&needle))
                || self.initialization_options.to_string().contains(&needle)
                || self.settings.to_string().contains(&needle)
        };
        // An installed server's folder isn't the bundle's.
        let bundled_server = uses("server") && self.install.is_none();
        if (uses("node") || uses("php") || bundled_server || uses("lsp")) && places.lsp.is_none() {
            return Err(Missing::Bundle);
        }
        if uses("node") && places.node.as_deref().is_none_or(|n| !n.is_file()) {
            return Err(Missing::Node);
        }
        if uses("php") && places.php.as_deref().is_none_or(|n| !n.is_file()) {
            return Err(Missing::Php);
        }
        if uses("server")
            && self.install.is_some()
            && places.server.as_deref().is_none_or(|s| !s.is_dir())
        {
            return Err(Missing::NotInstalled(self.name.clone()));
        }
        if uses("server") && places.server.as_deref().is_none_or(|s| !s.is_dir()) {
            return Err(Missing::Server(self.bundle.clone().unwrap_or_else(|| self.name.clone())));
        }
        let command = substitute(&self.command, places);
        let program = program(&command, places).ok_or_else(|| Missing::Program(command.clone()))?;
        Ok(Launch {
            program: program.into_os_string(),
            args: self.args.iter().map(|a| substitute(a, places).into()).collect(),
            env: self.env.iter().map(|(k, v)| (k.into(), substitute(v, places).into())).collect(),
            initialization_options: substitute_json(&self.initialization_options, places),
            settings: substitute_json(&self.settings, places),
            contents: self
                .contents
                .iter()
                .map(|(prefix, dir)| (prefix.clone(), PathBuf::from(substitute(dir, places))))
                .collect(),
            completion_kinds: crate::convert::CompletionKinds::parse(&self.completion_kinds)
                .unwrap_or_default(),
            cache: places.cache.clone().filter(|_| uses_anywhere("cache")),
            data: places.data.clone().filter(|_| uses_anywhere("data")),
            secret_options: self
                .secret_options
                .iter()
                .map(|(key, id)| (key.clone(), id.clone()))
                .collect(),
            show_messages: self.show_messages,
            on_initialized: self.on_initialized.clone(),
            transport: self.transport,
        })
    }
}

/// The file answering `url` among `contents` (a URL prefix, its folder): the rest of the
/// URL, its query and fragment left out, as a path in the folder — never outside it.
pub fn content_file(contents: &[(String, PathBuf)], url: &str) -> Option<PathBuf> {
    let url = url.split(['#', '?']).next().unwrap_or(url);
    contents.iter().find_map(|(prefix, dir)| {
        let rest = url.strip_prefix(prefix.as_str())?;
        let safe = !rest.is_empty()
            && rest.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
            && !rest.contains('\\')
            && !rest.contains(':');
        safe.then(|| rest.split('/').fold(dir.clone(), |path, part| path.join(part)))
    })
}

/// Where `command` is: absolute, in the app's `lsp/`, or in PATH.
fn program(command: &str, places: &Places) -> Option<PathBuf> {
    let path = Path::new(command);
    if path.is_absolute() {
        return executable(path);
    }
    if let Some(bundled) = places.lsp.as_ref().and_then(|l| executable(&l.join(path))) {
        return Some(bundled);
    }
    process::which(command)
}

/// The program at `path`: that file, or on Windows the same with `.exe` when it's named
/// without an extension.
fn executable(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    let exe = path.with_extension("exe");
    (cfg!(windows) && path.extension().is_none() && exe.is_file()).then_some(exe)
}

/// `text` with its placeholders replaced (an unknown one left as it is).
pub fn substitute(text: &str, places: &Places) -> String {
    let shown = |p: &Option<PathBuf>| p.as_deref().map(|p| p.to_string_lossy().into_owned());
    let mut out = text.to_owned();
    for (name, value) in [
        ("node", shown(&places.node)),
        ("php", shown(&places.php)),
        ("server", shown(&places.server)),
        ("server-uri", places.server.as_deref().map(crate::uri::from_path)),
        ("lsp", shown(&places.lsp)),
        ("root", Some(places.root.to_string_lossy().into_owned())),
        ("cache", shown(&places.cache)),
        ("data", shown(&places.data)),
        ("max-memory", Some(places.max_memory.to_string())),
    ] {
        if let Some(value) = value {
            out = out.replace(&format!("${{{name}}}"), &value);
        }
    }
    out
}

/// A JSON value with its strings' placeholders replaced; a string that is only
/// `${max-memory}` becomes the number.
pub fn substitute_json(value: &Value, places: &Places) -> Value {
    match value {
        Value::String(s) if s == "${max-memory}" => Value::from(places.max_memory),
        Value::String(s) => Value::String(substitute(s, places)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|v| substitute_json(v, places)).collect())
        }
        Value::Object(map) => Value::Object(
            map.iter().map(|(k, v)| (k.clone(), substitute_json(v, places))).collect(),
        ),
        other => other.clone(),
    }
}

/// The root a server is started at for file `path`: its nearest folder holding one of
/// `markers`, not above the project's `root` (none found: the project's root).
pub fn root_for(path: &Path, markers: &[String], root: &Path) -> PathBuf {
    let mut dir = path.parent();
    while let Some(d) = dir {
        if !d.starts_with(root) {
            break;
        }
        if markers.iter().any(|m| d.join(m).exists()) {
            return d.to_path_buf();
        }
        if d == root {
            break;
        }
        dir = d.parent();
    }
    root.to_path_buf()
}

#[cfg(test)]
#[path = "../tests/unit/spec.rs"]
mod tests;
