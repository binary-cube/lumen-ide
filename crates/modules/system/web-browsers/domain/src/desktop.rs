//! Linux: a desktop entry (`*.desktop`, the freedesktop.org format) read as text, whether it's
//! a browser, and the default browser named in a `mimeapps.list`.

/// The scheme handlers that make an application a browser.
const SCHEMES: [&str; 2] = ["x-scheme-handler/https", "x-scheme-handler/http"];

/// What a desktop entry says of its application.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    /// `Name` (not a translated one).
    pub name: String,
    /// `Exec`: its command line, with field codes (`%u`…).
    pub exec: String,
    /// `MimeType`: what it opens.
    pub mime: Vec<String>,
    /// `Type` is `Application`.
    pub application: bool,
    /// `NoDisplay` or `Hidden`: not one to show.
    pub hidden: bool,
}

impl DesktopEntry {
    /// It's a browser to offer: an application shown, with a command, opening web links.
    pub fn is_browser(&self) -> bool {
        self.application
            && !self.hidden
            && !self.exec.is_empty()
            && self.mime.iter().any(|m| SCHEMES.contains(&m.as_str()))
    }
}

/// The `[Desktop Entry]` group of `text` (other groups, an action's, are left out); `None`
/// when it has none.
pub fn parse(text: &str) -> Option<DesktopEntry> {
    let mut entry = DesktopEntry::default();
    let mut inside = false;
    let mut found = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
            found |= inside;
            continue;
        }
        if !inside || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        match key.trim() {
            "Name" => entry.name = value.to_owned(),
            "Exec" => entry.exec = value.to_owned(),
            "MimeType" => {
                entry.mime =
                    value.split(';').filter(|m| !m.is_empty()).map(str::to_owned).collect();
            }
            "Type" => entry.application = value == "Application",
            "NoDisplay" | "Hidden" => entry.hidden |= value == "true",
            _ => {}
        }
    }
    found.then_some(entry)
}

/// The default browser's desktop entry named by a `mimeapps.list` (its `[Default
/// Applications]` for https, else http): its file name (`browser.desktop`).
pub fn default_browser(mimeapps: &str) -> Option<String> {
    let mut inside = false;
    let mut found: [Option<String>; 2] = [None, None];
    for line in mimeapps.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Default Applications]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| inside) else { continue };
        let Some(at) = SCHEMES.iter().position(|s| *s == key.trim()) else { continue };
        let first = value.split(';').map(str::trim).find(|v| !v.is_empty());
        if found[at].is_none() {
            found[at] = first.map(str::to_owned);
        }
    }
    let [https, http] = found;
    https.or(http)
}

#[cfg(test)]
#[path = "../tests/unit/desktop.rs"]
mod tests;
