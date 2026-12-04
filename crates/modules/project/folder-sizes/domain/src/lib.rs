//! The `folder-sizes` module's domain: a folder's sizes (each node and what's under it, the
//! biggest kept and the rest summed), a measure as kept (when, how long, whether whole), how
//! far a measure has come, and the port the disk is reached through. Pure: the walk and the
//! files are the infrastructure's.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// The deepest folder listed apart (its JSON stays under the reader's nesting limit).
pub const DEPTH_MOST: usize = 40;
/// The most entries looked at in one measure.
pub const ENTRIES_MOST: u64 = 20_000_000;
/// The most sub-folders and files listed in a folder (the rest summed).
pub const FOLDERS_MOST: usize = 300;
pub const FILES_MOST: usize = 25;

/// A folder's or a file's size, and what's under it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub dir: bool,
    /// Several entries summed as one (past the counts listed).
    #[serde(default)]
    pub other: bool,
    /// Bytes, everything under it.
    pub size: u64,
    /// Files under it.
    pub files: u64,
    #[serde(default)]
    pub children: Vec<Node>,
}

/// How far a measure has come (read by its tab as it draws) and whether to stop.
#[derive(Debug, Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub entries: AtomicU64,
    /// Folders that couldn't be read.
    pub unreadable: AtomicU64,
    pub stop: AtomicBool,
}

impl Progress {
    /// Asked to stop, or past the most entries looked at.
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed) || self.entries.load(Ordering::Relaxed) >= ENTRIES_MOST
    }
}

/// The biggest `most` of `nodes`, the rest summed as one entry.
pub fn kept(mut nodes: Vec<Node>, most: usize, dir: bool) -> Vec<Node> {
    nodes.sort_by_key(|n| std::cmp::Reverse(n.size));
    if nodes.len() <= most {
        return nodes;
    }
    let rest = nodes.split_off(most);
    let other = Node {
        name: rest.len().to_string(),
        dir,
        other: true,
        size: rest.iter().map(|n| n.size).fold(0, u64::saturating_add),
        files: rest.iter().map(|n| n.files).fold(0, u64::saturating_add),
        children: Vec::new(),
    };
    nodes.push(other);
    nodes
}

/// A measure as kept: the folder, when it was measured, how long it took, whether it's whole,
/// and its sizes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// The folder measured, or the file (its root then not a folder).
    pub path: PathBuf,
    /// When (seconds since the epoch).
    pub at: i64,
    /// How long it took (milliseconds).
    pub took_ms: u64,
    /// Stopped at its limit of entries: not everything counted.
    #[serde(default)]
    pub partial: bool,
    /// Folders that couldn't be read.
    #[serde(default)]
    pub unreadable: u64,
    pub root: Node,
}

/// Where the measure of `folder` is kept, in the project's data folder `storage`.
pub fn report_file(storage: &Path, folder: &Path) -> PathBuf {
    let hash =
        folder.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        });
    storage.join("folder-sizes").join(format!("{hash:016x}.json"))
}

/// The disk as the module reaches it: a folder measured, a measure kept and read back.
pub trait SizesDisk: Send + Sync {
    /// `root` measured, counted in `progress` as it goes (`None`: it can't be read at all).
    fn measure(&self, root: &Path, progress: &Progress) -> Option<Node>;
    /// The measure kept of `folder` in the project's data folder `storage`, if it's that
    /// folder's.
    fn load(&self, storage: &Path, folder: &Path) -> Option<Report>;
    /// `report` kept in `storage`.
    fn save(&self, storage: &Path, report: &Report) -> std::io::Result<()>;
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
