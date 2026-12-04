//! Windows: the registry's answers read as text — what `reg query` prints — to find the
//! browsers (`StartMenuInternet`'s keys, each with its name and its command) and the default
//! one (the `https` link's `UserChoice`, a program id whose command is a browser's).

/// A registry key as printed: its path and its values (name, value; the default value's name
/// is empty).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Key {
    pub path: String,
    pub values: Vec<(String, String)>,
}

impl Key {
    /// Value `name`'s data (`""`: the key's default value).
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// The value types `reg query` prints between a value's name and its data.
const TYPES: [&str; 6] =
    ["REG_SZ", "REG_EXPAND_SZ", "REG_MULTI_SZ", "REG_DWORD", "REG_QWORD", "REG_BINARY"];

/// What `reg query … /s` printed, as its keys (a line starting with `HKEY_` begins one; an
/// indented line `name    TYPE    data` is one of its values). The default value, named `""`
/// here, is printed with a name in parentheses in the system's language (`(Default)`,
/// `(Implicit)`, `(Standard)`…): a value's own name never is.
pub fn parse_query(text: &str) -> Vec<Key> {
    let mut keys: Vec<Key> = Vec::new();
    for line in text.lines() {
        if line.starts_with("HKEY_") {
            keys.push(Key { path: line.trim().to_owned(), values: Vec::new() });
            continue;
        }
        let Some(key) = keys.last_mut() else { continue };
        let line = line.trim();
        let Some((name, data)) = TYPES.iter().find_map(|t| {
            let at = line.find(&format!("    {t}"))?;
            let rest = line[at + 4 + t.len()..].trim_start();
            Some((line[..at].trim(), rest))
        }) else {
            continue;
        };
        let name = if name.starts_with('(') && name.ends_with(')') { "" } else { name };
        key.values.push((name.to_owned(), data.to_owned()));
    }
    keys
}

/// A browser registered under `StartMenuInternet`: its key's last part (its id), its name and
/// its command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    pub id: String,
    pub name: String,
    pub command: String,
}

/// The browsers in `keys` (a `StartMenuInternet` listing with `/s`): each `<root>\<id>` key's
/// default value is its name, its `<id>\shell\open\command` key's default value its command.
pub fn browsers(keys: &[Key]) -> Vec<Registered> {
    let mut found = Vec::new();
    for key in keys {
        let Some(id) = browser_id(&key.path) else { continue };
        let command_path = format!("{}\\shell\\open\\command", key.path);
        let Some(command) = keys
            .iter()
            .find(|k| k.path.eq_ignore_ascii_case(&command_path))
            .and_then(|k| k.value(""))
        else {
            continue;
        };
        let name = key.value("").filter(|n| !n.is_empty()).unwrap_or(id);
        found.push(Registered {
            id: id.to_owned(),
            name: name.to_owned(),
            command: command.to_owned(),
        });
    }
    found
}

/// `path`'s browser id when it's a browser's own key (`…\StartMenuInternet\<id>`).
fn browser_id(path: &str) -> Option<&str> {
    let lower = path.to_ascii_lowercase();
    let at = lower.find("\\startmenuinternet\\")? + "\\startmenuinternet\\".len();
    let id = &path[at..];
    (!id.is_empty() && !id.contains('\\')).then_some(id)
}

/// The default browser among `found`: the one whose program is the same as the command of
/// the `https` link's chosen program (`default_command`, the `UserChoice` program id's
/// `shell\open\command`), compared by their programs only (their arguments differ).
pub fn default_of<'a>(found: &'a [Registered], default_command: &str) -> Option<&'a Registered> {
    let program = crate::command::program_of(default_command)?.to_ascii_lowercase();
    found.iter().find(|b| {
        crate::command::program_of(&b.command).is_some_and(|p| p.to_ascii_lowercase() == program)
    })
}

/// `text` with its `%NAME%` variables replaced by what `lookup` gives (a command kept as
/// `REG_EXPAND_SZ`: `%ProgramFiles%\…`); one it doesn't know, and a lone `%`, stay as written.
pub fn expand(text: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let name = &after[..end];
        match lookup(name).filter(|_| !name.is_empty() && !name.contains(char::is_whitespace)) {
            Some(value) => {
                out.push_str(&value);
                rest = &after[end + 1..];
            }
            // Not a variable (`50%`, `%1`): the `%` kept, the search goes on after it.
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[path = "../tests/unit/registry.rs"]
mod tests;
