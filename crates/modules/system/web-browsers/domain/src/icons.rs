//! Which mark a browser is shown with: found by the system's id for it or its name (a word of
//! them), among the marks the module has (`browser-<name>`); none: the generic globe.

/// The marks there are, each with the words that tell its browser (lowercase): one of them in
/// the browser's id or name, as a whole word (`arc`, not "search").
const MARKS: [(&str, &[&str]); 11] = [
    ("browser-chrome", &["chrome"]),
    ("browser-firefox", &["firefox"]),
    ("browser-safari", &["safari"]),
    ("browser-brave", &["brave"]),
    ("browser-opera", &["opera"]),
    ("browser-vivaldi", &["vivaldi"]),
    ("browser-arc", &["arc", "thebrowser"]),
    ("browser-duckduckgo", &["duckduckgo"]),
    ("browser-tor", &["torbrowser", "tor"]),
    ("browser-zen", &["zen"]),
    ("browser-librewolf", &["librewolf"]),
];

/// The mark of the browser known by `id` and called `name` (`None`: none of ours: the globe).
pub fn icon_for(id: &str, name: &str) -> Option<&'static str> {
    let words: Vec<String> = [id, name]
        .iter()
        .flat_map(|text| text.split(|c: char| !c.is_ascii_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    MARKS
        .iter()
        .find(|(_, tells)| tells.iter().any(|t| words.iter().any(|w| w == t)))
        .map(|(mark, _)| *mark)
}

#[cfg(test)]
#[path = "../tests/unit/icons.rs"]
mod tests;
