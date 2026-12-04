//! The `folder-sizes` module's infrastructure: the disk as its domain's port asks
//! ([`SizesDisk`]). A folder is walked (links never followed, a folder that can't be read
//! skipped and counted, within the domain's limits, stopping when asked); a measure is kept
//! as JSON in the project's data folder (`folder-sizes/<folder's hash>.json`), through a
//! temporary file renamed over the old one, and read back as hostile input (another folder's,
//! broken: not taken).

use std::path::Path;
use std::sync::atomic::Ordering;

use folder_sizes_domain::{
    DEPTH_MOST, FILES_MOST, FOLDERS_MOST, Node, Progress, Report, SizesDisk, kept, report_file,
};

/// The local disk.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalDisk;

impl SizesDisk for LocalDisk {
    fn measure(&self, root: &Path, progress: &Progress) -> Option<Node> {
        measure(root, progress)
    }

    fn load(&self, storage: &Path, folder: &Path) -> Option<Report> {
        load(storage, folder)
    }

    fn save(&self, storage: &Path, report: &Report) -> std::io::Result<()> {
        save(storage, report)
    }
}

/// `root` measured. `None`: it can't be read at all. A file is measured alone: the root is
/// the file (`dir: false`), its one slice itself, never its folder. The root's own link is
/// followed (a project opened through a link, a linked folder right-clicked); below it,
/// none is.
fn measure(root: &Path, progress: &Progress) -> Option<Node> {
    let entry = std::fs::metadata(root).ok()?;
    if entry.is_file() {
        let name = kernel::paths::file_name(root);
        progress.files.fetch_add(1, Ordering::Relaxed);
        progress.bytes.fetch_add(entry.len(), Ordering::Relaxed);
        let file = Node { name, size: entry.len(), files: 1, ..Node::default() };
        return Some(Node { children: vec![file.clone()], ..file });
    }
    std::fs::read_dir(root).ok()?;
    let name = kernel::paths::file_name(root);
    Some(folder(Visit { path: root, name, depth: 0 }, progress))
}

/// A folder to walk: where it is, its name, how deep it is.
struct Visit<'a> {
    path: &'a Path,
    name: String,
    depth: usize,
}

fn folder(visit: Visit<'_>, progress: &Progress) -> Node {
    let Visit { path, name, depth } = visit;
    let mut node = Node { name, dir: true, ..Node::default() };
    let Ok(entries) = std::fs::read_dir(path) else {
        progress.unreadable.fetch_add(1, Ordering::Relaxed);
        return node;
    };
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for entry in entries.flatten() {
        if progress.stopped() {
            break;
        }
        progress.entries.fetch_add(1, Ordering::Relaxed);
        // The entry itself (a link isn't followed).
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let child = folder(Visit { path: &entry.path(), name, depth: depth + 1 }, progress);
            node.size = node.size.saturating_add(child.size);
            node.files = node.files.saturating_add(child.files);
            // Past the depth listed: summed into this one only.
            if depth < DEPTH_MOST {
                folders.push(child);
            }
        } else {
            let size = entry.metadata().map_or(0, |m| m.len());
            progress.files.fetch_add(1, Ordering::Relaxed);
            progress.bytes.fetch_add(size, Ordering::Relaxed);
            node.size = node.size.saturating_add(size);
            node.files = node.files.saturating_add(1);
            files.push(Node {
                name: entry.file_name().to_string_lossy().into_owned(),
                size,
                files: 1,
                ..Node::default()
            });
        }
    }
    node.children = kept(folders, FOLDERS_MOST, true);
    node.children.extend(kept(files, FILES_MOST, false));
    node.children.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    node
}

/// The measure kept of `folder`, if there's one (and it's that folder's).
fn load(storage: &Path, folder: &Path) -> Option<Report> {
    let text = std::fs::read_to_string(report_file(storage, folder)).ok()?;
    let report: Report = serde_json::from_str(&text).ok()?;
    (report.path == folder).then_some(report)
}

/// `report` kept (through a temporary file renamed over the old one).
fn save(storage: &Path, report: &Report) -> std::io::Result<()> {
    let path = report_file(storage, &report.path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string(report).map_err(std::io::Error::other)?;
    let temp =
        path.with_extension(format!("{}.tmp", kernel::id::uuid_text(kernel::id::new_uuid())));
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, &path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
