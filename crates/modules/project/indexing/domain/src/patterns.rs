//! What's typed in a project search, read as a pattern: a file name's (`*.png`) listed by
//! name, a regular expression's error said on one line.

use workspace::FileMatch;

/// The most files a file name's pattern lists.
pub const NAMED_MOST: usize = 200;

/// `pattern` reads as a file name's (a `*` or `?`, nothing else of a regular expression's):
/// `*.png`, `src/*.php`, `test_??.rs`.
pub fn looks_like_glob(pattern: &str) -> bool {
    let pattern = pattern.trim();
    !pattern.is_empty()
        && pattern.contains(['*', '?'])
        && !pattern.contains(['\\', '(', ')', '|', '^', '$', '+', '{', '}'])
}

/// The project's files matching `pattern`: by their name, or by their path when it has a
/// `/` — their name lit, at most [`NAMED_MOST`].
pub fn files_named(files: &[String], pattern: &str) -> Vec<FileMatch> {
    let by_path = pattern.contains('/');
    files
        .iter()
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            kernel::paths::glob_match(pattern, if by_path { path } else { name })
        })
        .take(NAMED_MOST)
        .map(|path| FileMatch { path: path.clone(), score: 0, name_positions: Vec::new() })
        .collect()
}

/// What's wrong with a pattern, on one line: a regular expression's error says it on its
/// last (`error: repetition operator missing expression`), over the pattern and a caret.
pub fn readable_error(error: &str) -> String {
    let line = error.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(error).trim();
    let line = line.strip_prefix("error:").map_or(line, str::trim);
    let mut chars = line.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
