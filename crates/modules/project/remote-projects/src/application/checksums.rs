//! The properties' checksums as a model (the component rule): each chosen file's digest —
//! computed on the server where it can (its tools, FTP's `HASH`), else downloaded and
//! computed here — compared with the local copy's.
//!
//! The run is its effects, on `remote-checksum`: connected once, then one file after the
//! other, the session passed from each file's job to the next (never one per file). A newer
//! run, a stop or the model let go stops the one going (its flag, which the download looks
//! at); its answers are let go. One that falls is said as failed for its file.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use remote::application::{Connector, RemoteFs};
use remote::properties::{Algo, Checksum};

/// The pool the checksums run on.
const POOL: &str = "remote-checksum";

/// How a file compares with its local copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Local {
    Same,
    Different,
    /// No local copy (not brought here, on demand), or unreadable.
    Missing,
}

/// A file's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sum {
    /// Not computed (yet).
    Waiting,
    Done {
        sum: Checksum,
        local: Local,
    },
    Failed(String),
}

/// A run asked (of the files listed): through which connector, the local copy's root, the
/// algorithm.
pub struct Asked {
    pub connector: Arc<dyn Connector>,
    pub local: PathBuf,
    pub algo: Algo,
}

/// The model's state.
#[derive(Default)]
pub struct ChecksumsRun {
    /// The files (relative paths) and their digests.
    pub rows: Tracked<Vec<(String, Sum)>>,
    asked: Option<Asked>,
    /// The run going: its connector, root and algorithm, its session (between files), the
    /// next file, whether a job goes, its stop.
    connector: Option<Arc<dyn Connector>>,
    local: PathBuf,
    algo: Option<Algo>,
    fs: Option<Box<dyn RemoteFs>>,
    next: Option<usize>,
    going: bool,
    stop: Arc<AtomicBool>,
    runs: u64,
}

impl std::fmt::Debug for ChecksumsRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChecksumsRun").field("rows", &self.rows.get().len()).finish_non_exhaustive()
    }
}

impl Drop for ChecksumsRun {
    /// The dialog closed: what still runs stops.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What changes it.
pub enum ChecksumsMessage {
    /// These files, nothing computed.
    Files(Vec<String>),
    /// Every file's digest computed.
    Start(Asked),
    /// The run going stopped; the rows waiting again.
    Stop,
    /// Run `n` connected (or why not).
    Connected(u64, Result<Box<dyn RemoteFs>, String>),
    /// Run `n`'s file `i` computed (`None`: stopped), the session given back.
    Summed(u64, usize, Option<Sum>, Option<Box<dyn RemoteFs>>),
    /// A row shown as given (snapshots, tests).
    #[cfg(any(test, feature = "snapshot"))]
    Set(usize, Sum),
}

impl ChecksumsRun {
    /// A run goes.
    pub fn running(&self) -> bool {
        self.next.is_some() || self.asked.is_some()
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.stop = Arc::default();
        self.runs += 1;
        self.next = None;
        self.going = false;
        self.fs = None;
        self.asked = None;
    }
}

impl Model for ChecksumsRun {
    type Message = ChecksumsMessage;
    const NAME: &'static str = "remote-checksums";

    fn apply(&mut self, message: ChecksumsMessage, write: &mut Write) {
        match message {
            ChecksumsMessage::Files(paths) => {
                self.stop();
                self.rows.set(write, paths.into_iter().map(|p| (p, Sum::Waiting)).collect());
            }
            ChecksumsMessage::Start(asked) => {
                self.stop();
                self.rows.update(write, |rows| {
                    rows.iter_mut().for_each(|(_, sum)| *sum = Sum::Waiting);
                });
                self.asked = Some(asked);
            }
            // What was computed stays; the rest waits.
            ChecksumsMessage::Stop => self.stop(),
            ChecksumsMessage::Connected(n, connected) => {
                if n != self.runs {
                    return;
                }
                self.going = false;
                match connected {
                    Ok(fs) => {
                        self.fs = Some(fs);
                        self.next = Some(0);
                    }
                    Err(why) => {
                        self.next = None;
                        self.rows.update(write, |rows| {
                            rows.iter_mut().for_each(|(_, sum)| *sum = Sum::Failed(why.clone()));
                        });
                    }
                }
                self.rows.update(write, |_| {});
            }
            ChecksumsMessage::Summed(n, i, sum, fs) => {
                if n != self.runs {
                    return;
                }
                self.going = false;
                let Some(sum) = sum else {
                    self.next = None;
                    return;
                };
                self.fs = fs;
                self.rows.update(write, |rows| {
                    if let Some(row) = rows.get_mut(i) {
                        row.1 = sum;
                    }
                });
                let after = i + 1;
                self.next = (after < self.rows.get().len() && self.fs.is_some()).then_some(after);
            }
            #[cfg(any(test, feature = "snapshot"))]
            ChecksumsMessage::Set(i, sum) => self.rows.update(write, |rows| {
                if let Some(row) = rows.get_mut(i) {
                    row.1 = sum;
                }
            }),
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ChecksumsMessage>) {
        let n = self.runs;
        if let Some(Asked { connector, local, algo }) = self.asked.take() {
            self.connector = Some(Arc::clone(&connector));
            self.local = local;
            self.algo = Some(algo);
            self.going = true;
            let job = move || {
                ChecksumsMessage::Connected(n, connector.connect().map_err(|e| e.to_string()))
            };
            let gave = ChecksumsMessage::Connected(n, Err(i18n::t("remote.checksum_stopped")));
            run.start_or(Work::on(POOL), ("connect", n), (job, gave));
            return;
        }
        if self.going {
            return;
        }
        let (Some(i), Some(algo)) = (self.next, self.algo) else { return };
        let Some(mut fs) = self.fs.take() else { return };
        let Some(path) = self.rows.get().get(i).map(|(p, _)| p.clone()) else { return };
        self.going = true;
        let (local, stop) = (self.local.clone(), Arc::clone(&self.stop));
        let job = move || {
            let sum = sum_of(fs.as_mut(), (&local, &path), (algo, &stop));
            ChecksumsMessage::Summed(n, i, sum, Some(fs))
        };
        let fell = Sum::Failed(i18n::t("remote.checksum_stopped"));
        let gave = ChecksumsMessage::Summed(n, i, Some(fell), None);
        run.start_or(Work::on(POOL), ("file", n * 1_000_000 + i as u64), (job, gave));
    }
}

/// File `path`'s digest (the server's where it can, else downloaded and computed here),
/// compared with the local copy under `local`. `None`: stopped.
pub fn sum_of(
    fs: &mut dyn RemoteFs,
    (local, path): (&Path, &str),
    (algo, stop): (Algo, &AtomicBool),
) -> Option<Sum> {
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    let sum = match fs.checksum(path, algo) {
        Ok(Some(hex)) => Ok(Checksum { algo, hex, on_server: true }),
        Ok(None) => fs
            .read_moving(path, &mut |_| !stop.load(Ordering::Relaxed))
            .map_err(|e| e.to_string())
            .and_then(|bytes| digest(algo, bytes.as_slice()).map_err(|e| e.to_string()))
            .map(|hex| Checksum { algo, hex, on_server: false }),
        Err(e) => Err(e.to_string()),
    };
    Some(match sum {
        Ok(sum) => {
            let local = compare(&local_file(local, path), algo, &sum.hex);
            Sum::Done { sum, local }
        }
        Err(_) if stop.load(Ordering::Relaxed) => return None,
        Err(why) => Sum::Failed(why),
    })
}

/// A relative path (with `/`) under `root`, part by part (the system's separators).
fn local_file(root: &Path, relative: &str) -> PathBuf {
    relative.split('/').filter(|p| !p.is_empty()).fold(root.to_path_buf(), |p, part| p.join(part))
}

/// How the local copy at `file` compares with digest `hex`.
fn compare(file: &Path, algo: Algo, hex: &str) -> Local {
    match remote_local::reader(file).and_then(|f| digest(algo, f)) {
        Ok(here) if here == hex => Local::Same,
        Ok(_) => Local::Different,
        Err(_) => Local::Missing,
    }
}

/// The digest of what `read` gives, in lower-case hex (read in pieces: a big file is never
/// held whole).
pub fn digest(algo: Algo, read: impl Read) -> std::io::Result<String> {
    fn run<D: sha2::Digest>(mut read: impl Read) -> std::io::Result<String> {
        let mut hasher = D::new();
        let mut chunk = vec![0; 64 * 1024];
        loop {
            let n = read.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            hasher.update(&chunk[..n]);
        }
        Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
    match algo {
        Algo::Sha512 => run::<sha2::Sha512>(read),
        Algo::Sha384 => run::<sha2::Sha384>(read),
        Algo::Sha256 => run::<sha2::Sha256>(read),
        Algo::Sha224 => run::<sha2::Sha224>(read),
        Algo::Sha1 => run::<sha1::Sha1>(read),
        Algo::Md5 => run::<md5::Md5>(read),
    }
}
