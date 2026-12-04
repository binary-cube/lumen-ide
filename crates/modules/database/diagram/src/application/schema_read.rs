//! A database's relations as a model (the component rule): the structure read (with how
//! far the read got, and how to stop it), and what's shown laid out.
//!
//! Reading and laying out are its effects, on the module's thread. A newer read stops the
//! one going (the database's own cancel, which it checks as it goes) and its answer is let
//! go; the model let go stops it too. A newer layout replaces one not begun. One that falls
//! ends its wait: a read with nothing new, a layout with the one shown kept.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use database::Cancel;
use database::diagram::{DiagramRequest, SchemaGraph};
use database::relations::{Candidate, RelationNotes, infer};
use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};

use crate::THREAD;
use crate::layout::{DiagramLayout, Shown, lay_out};

/// What a read gives: the graph of the engine's keys, the relations its names say, what
/// the user decided.
#[derive(Debug)]
pub struct Read {
    pub graph: SchemaGraph,
    pub found: Vec<Candidate>,
    pub notes: RelationNotes,
}

/// A read's answer: what it read, or why not (`None`: stopped).
pub type ReadAnswer = Option<Result<Read, String>>;

/// A layout's answer: what was laid out, of which graph, and the layout.
pub type Laid = (Shown, Arc<SchemaGraph>, DiagramLayout);

/// How far a read got: the tables read, of how many. Written by the read as it goes, read
/// by the paint.
// shared with workers: the read's progress, counted at each table, drawn while it goes.
pub type Progress = Arc<(AtomicUsize, AtomicUsize)>;

/// The model's state.
#[derive(Default)]
pub struct SchemaRead {
    /// The read asked (the source, and who's woken as it goes); the one going, its stop and
    /// its progress.
    asked: Option<(DiagramRequest, kernel::Wake)>,
    going: Option<(Cancel, Progress)>,
    /// What was read last (taken once).
    pub read: Tracked<Option<Handoff<ReadAnswer>>>,
    reads: Tracked<u64>,
    /// The layout asked, the one going (what, of which graph).
    lay: bool,
    pub laying: Option<(Shown, Arc<SchemaGraph>)>,
    /// What was laid out last (taken once).
    pub laid: Tracked<Option<Handoff<Laid>>>,
    lays: Tracked<u64>,
}

impl std::fmt::Debug for SchemaRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SchemaRead").field("reading", &self.going.is_some()).finish_non_exhaustive()
    }
}

impl Drop for SchemaRead {
    fn drop(&mut self) {
        if let Some((cancel, _)) = &self.going {
            cancel.cancel();
        }
    }
}

/// What changes it.
pub enum SchemaMessage {
    /// The source's structure read (again), `wake` told as it goes.
    Read(DiagramRequest, kernel::Wake),
    /// Read `n`'s answer.
    ReadEnded(u64, ReadAnswer),
    /// What's shown laid out, of this graph.
    Lay(Shown, Arc<SchemaGraph>),
    /// The layout going let go (laid out here and now instead).
    StopLaying,
    /// Layout `n`'s answer (`None`: it fell).
    LaidOut(u64, Option<DiagramLayout>),
}

impl SchemaRead {
    /// How far the read going got (`None`: none goes).
    pub fn progress(&self) -> Option<(usize, usize)> {
        let (_, progress) = self.going.as_ref()?;
        Some((progress.0.load(Ordering::Relaxed), progress.1.load(Ordering::Relaxed)))
    }

    /// A read goes.
    pub fn reading(&self) -> bool {
        self.going.is_some()
    }
}

impl Model for SchemaRead {
    type Message = SchemaMessage;
    const NAME: &'static str = "relations";

    fn apply(&mut self, message: SchemaMessage, write: &mut Write) {
        match message {
            SchemaMessage::Read(request, wake) => {
                if let Some((cancel, _)) = self.going.take() {
                    cancel.cancel();
                }
                self.going = Some((Cancel::default(), Arc::default()));
                self.asked = Some((request, wake));
                self.reads.update(write, |n| *n += 1);
            }
            SchemaMessage::ReadEnded(n, answer) => {
                if n == *self.reads.get() {
                    self.going = None;
                    self.read.set(write, Some(Handoff::new(answer)));
                }
            }
            SchemaMessage::Lay(shown, graph) => {
                self.laying = Some((shown, graph));
                self.lay = true;
                self.lays.update(write, |n| *n += 1);
            }
            SchemaMessage::StopLaying => {
                self.laying = None;
                self.lays.update(write, |n| *n += 1);
            }
            SchemaMessage::LaidOut(n, layout) => {
                if n != *self.lays.get() {
                    return;
                }
                let Some((shown, graph)) = self.laying.take() else { return };
                if let Some(layout) = layout {
                    self.laid.set(write, Some(Handoff::new((shown, graph, layout))));
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, SchemaMessage>) {
        if let Some((request, wake)) = self.asked.take()
            && let Some((cancel, progress)) = self.going.clone()
        {
            let n = *self.reads.get();
            let job =
                move || SchemaMessage::ReadEnded(n, read(&request, &cancel, (&progress, wake)));
            run.start_or(Work::on(THREAD), ("read", n), (job, SchemaMessage::ReadEnded(n, None)));
        }
        if std::mem::take(&mut self.lay)
            && let Some((shown, graph)) = self.laying.clone()
        {
            let n = *self.lays.get();
            let job = move || SchemaMessage::LaidOut(n, Some(lay_out(&graph, &shown)));
            run.start_or(Work::on(THREAD), ("lay", n), (job, SchemaMessage::LaidOut(n, None)));
        }
    }
}

/// The source's structure read (stopped by `stop`), its progress counted: the app woken at
/// most every [`TELL_EVERY_MS`] (thousands of tables read: not a wake each), and at the
/// last.
fn read(
    request: &DiagramRequest,
    stop: &Cancel,
    (counts, wake): (&Progress, kernel::Wake),
) -> ReadAnswer {
    let started = std::time::Instant::now();
    // When it was last woken (0: never; the first table wakes it).
    let last = AtomicU64::new(0);
    let tell = move |done: usize, total: usize| {
        counts.0.store(done, Ordering::Relaxed);
        counts.1.store(total, Ordering::Relaxed);
        let now = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let before = last.load(Ordering::Relaxed);
        let due = before == 0 || now.saturating_sub(before) >= TELL_EVERY_MS;
        if due || done >= total {
            last.store(now.max(1), Ordering::Relaxed);
            wake();
        }
    };
    let read = request.access.read(request.schema.as_deref(), stop, &tell);
    if stop.is_cancelled() {
        return None;
    }
    Some(read.map_err(|e| e.to_string()).map(|tables| {
        let graph = SchemaGraph::new(tables);
        let found = infer(&graph);
        Read { graph, found, notes: request.access.notes() }
    }))
}

/// How often a read's progress wakes the app at most (milliseconds).
const TELL_EVERY_MS: u64 = 50;

#[cfg(test)]
#[path = "../../tests/unit/application/schema_read.rs"]
mod tests;
