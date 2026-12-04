//! What a run keeps: the cookies, the response saved (the newest kept, a private one never logged).

use super::*;

/// What a run changed in the project's cookies applied to the ones kept (another run may
/// have changed them meanwhile: its changes stay), written to their file only if they changed
/// — under the lock, so two runs' writes don't cross.
pub(super) fn keep_cookies(runs: &Runs, folder: &Path, (before, after): (&CookieJar, &CookieJar)) {
    let mut kept = runs.cookies.locked();
    let jar = kept.get_or_insert_with(|| before.clone());
    if jar.apply_changes(before, after) {
        // Readable by the user only: cookies are sessions.
        let _ = crate::files().write_private(&folder.join("cookies"), jar.to_text().as_bytes());
    }
}

/// The project's cookies: as kept in memory, else read from its file.
pub(super) fn cookies(runs: &Runs, folder: &Path) -> CookieJar {
    let kept = runs.cookies.locked().clone();
    kept.unwrap_or_else(|| {
        let text = crate::files().load(&folder.join("cookies")).unwrap_or_default();
        CookieJar::from_text(&text, System::default().now())
    })
}

/// The response's body written for the editor (its extension its type's), the oldest past
/// [`KEPT`] removed. `None`: it couldn't be.
pub(super) fn save(
    folder: &Path,
    response: &mut http_requests::transport::Incoming,
) -> Option<PathBuf> {
    let dir = folder.join("responses");
    let files = crate::files();
    files.make_dir(&dir).ok()?;
    let extension = crate::format::extension(response.media_type().as_deref());
    let stamp = http_requests::vars::iso_timestamp(System::default().now()).replace([':', '-'], "");
    // A few characters of a fresh id after the time: runs in the same second keep theirs.
    let unique = format!("{:08x}", kernel::id::new_uuid() as u32);
    let path = dir.join(format!(
        "{}.{unique}.{}.{extension}",
        stamp.trim_end_matches('Z'),
        response.status
    ));
    match &mut response.body {
        IncomingBody::Memory(bytes) => files.write(&path, bytes).ok()?,
        // Too large to hold: the file it was read into moved there (and the response says so).
        IncomingBody::File { path: spilled, .. } => {
            files.rename(spilled, &path).ok()?;
            spilled.clone_from(&path);
        }
    }
    keep_newest(&dir);
    Some(path)
}

/// The largest `# @no-log` body held in memory only (a larger one gets a private copy).
pub(super) const NOT_LOGGED_KEPT: usize = 1024 * 1024;

/// A body's private copy in `dir` (the module's own folder, never the history).
pub(super) fn keep_private(dir: &Path, bytes: &[u8]) -> Option<PathBuf> {
    let path = dir.join(format!("{}.body", kernel::id::uuid_text(kernel::id::new_uuid())));
    crate::files().write(&path, bytes).ok()?;
    Some(path)
}

/// Only the newest [`KEPT`] files of `dir` kept (by when they were written).
pub(crate) fn keep_newest(dir: &Path) {
    let files = crate::files();
    let mut kept: Vec<(SystemTime, PathBuf)> =
        files.list(dir).into_iter().map(|e| (e.modified.unwrap_or(UNIX_EPOCH), e.path)).collect();
    kept.sort();
    let extra = kept.len().saturating_sub(KEPT);
    for (_, old) in &kept[..extra] {
        let _ = files.remove(old);
    }
}
