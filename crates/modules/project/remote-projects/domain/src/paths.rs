//! Server paths as the module writes them: joined, their parent, as a key.

/// `/var/www` + `shop` → `/var/www/shop`.
pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') { format!("{dir}{name}") } else { format!("{dir}/{name}") }
}
/// The folder above `dir` (`/` stays).
pub fn parent(dir: &str) -> String {
    let trimmed = dir.trim_end_matches('/');
    match trimmed.rsplit_once('/') {
        Some(("", _)) | None => "/".into(),
        Some((up, _)) => up.into(),
    }
}
/// A server folder as a key: no trailing `/` (the root stays `/`).
pub fn folder_key(dir: &str) -> String {
    match dir.trim_end_matches('/') {
        "" => "/".into(),
        trimmed => trimmed.into(),
    }
}
