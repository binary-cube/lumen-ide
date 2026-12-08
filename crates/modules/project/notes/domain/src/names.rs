//! Names given to a note's pages and attachments: safe on every disk (no folder in them, no
//! character Windows refuses, no name it reserves, nothing hidden), never empty, bounded,
//! and made unique beside the ones taken (`photo (2).png`).

/// The longest name kept (characters, its extension included).
pub const MAX_NAME: usize = 120;
/// A page's extension.
pub const PAGE_EXTENSION: &str = "md";

/// Names Windows reserves (whatever their extension).
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// `raw` as a file name (its last part, if it was a path): characters a disk refuses
/// replaced by `-`, no leading dots or spaces, no trailing dots or spaces, a reserved name
/// prefixed, cut; `fallback` when nothing's left.
pub fn file_name(raw: &str, fallback: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let cleaned: String = kernel::Text::of(last)
        .one_line()
        .without_controls()
        .without_invisible()
        .into_string()
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') { '-' } else { c })
        .collect();
    let trimmed = cleaned.trim_start_matches(['.', ' ']).trim_end_matches(['.', ' ']);
    let name = cut(trimmed);
    if name.is_empty() {
        return fallback.to_owned();
    }
    let stem = name.split('.').next().unwrap_or_default().to_ascii_lowercase();
    if RESERVED.contains(&stem.as_str()) { format!("_{name}") } else { name }
}

/// `name` cut to [`MAX_NAME`] characters, its extension kept.
fn cut(name: &str) -> String {
    if name.chars().count() <= MAX_NAME {
        return name.to_owned();
    }
    let (stem, ext) = split(name);
    let room = MAX_NAME.saturating_sub(ext.chars().count() + 1).max(1);
    let stem: String = stem.chars().take(room).collect();
    if ext.is_empty() { stem } else { format!("{stem}.{ext}") }
}

/// A name's stem and extension (`photo.png` → `photo`, `png`; a dot first isn't one).
pub fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i + 1..]),
        _ => (name, ""),
    }
}

/// A page's file name for `raw` (a title typed: `Meeting notes` → `Meeting notes.md`).
pub fn page_name(raw: &str, fallback: &str) -> String {
    let name = file_name(raw, fallback);
    let (_, ext) = split(&name);
    if ext.eq_ignore_ascii_case(PAGE_EXTENSION) { name } else { format!("{name}.{PAGE_EXTENSION}") }
}

/// `name` is a page's name as kept (a Markdown file's, nothing else in it).
pub fn is_page(name: &str) -> bool {
    file_name(name, "") == name && split(name).1.eq_ignore_ascii_case(PAGE_EXTENSION)
}

/// `name`, or `name (2)`, `name (3)`… — the first one `taken` says is free (the comparison
/// is the caller's: a disk may not tell case apart).
pub fn unique(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, ext) = split(name);
    (2..10_000)
        .map(
            |n| {
                if ext.is_empty() { format!("{stem} ({n})") } else { format!("{stem} ({n}).{ext}") }
            },
        )
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| name.to_owned())
}

/// `name` is an image a page shows inline (by its extension).
pub fn is_image(name: &str) -> bool {
    let ext = split(name).1.to_ascii_lowercase();
    matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif")
}

#[cfg(test)]
#[path = "../tests/unit/names.rs"]
mod tests;
