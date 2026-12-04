//! The user's own environment files kept out of the repository: their names added to the
//! project's `.gitignore` (a pattern without a slash matches them in every folder), unless it
//! ignores them already.

/// What's ignored: the private and the local environment files.
pub const IGNORED: &[&str] = &[http_requests::env::PRIVATE, http_requests::env::LOCAL];

/// `gitignore`'s text with the lines of [`IGNORED`] it lacks added (`None`: none lacked).
pub fn with_ignored(gitignore: &str) -> Option<String> {
    let lacking: Vec<&str> = IGNORED
        .iter()
        .copied()
        .filter(|name| !gitignore.lines().any(|l| l.trim().trim_start_matches(['/', '*']) == *name))
        .collect();
    if lacking.is_empty() {
        return None;
    }
    let mut out = gitignore.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("# The HTTP client's private environments (the user's own)\n");
    for name in lacking {
        out.push_str(name);
        out.push('\n');
    }
    Some(out)
}

#[cfg(test)]
#[path = "../tests/unit/private_files.rs"]
mod tests;
