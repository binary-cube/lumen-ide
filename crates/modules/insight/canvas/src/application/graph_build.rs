//! The canvas's graph as a model (the component rule): the project it's built from, the
//! catalog of what can be jumped to (kept while the files don't change), and the graph built
//! last. Building is its effect, on a pool of its own (`graph`): a newer request makes an
//! older one give up (it looks at a flag as it goes), and its answer is let go; one that fell
//! ends the wait with nothing built.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use canvas_domain::Sources;
use code_intelligence::{CatalogEntry, DepGraph};
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use workbench_model::ProjectQueries;

/// The pool graphs are built on.
const POOL: &str = "graph";

/// The catalog kept: for which file list (its `Arc`) and generation.
type CatalogKey = (usize, u64);

/// The model's state.
pub struct GraphBuild {
    /// The project's sources, as the domain's port.
    sources: Arc<dyn Sources>,
    queries: Option<Arc<dyn ProjectQueries>>,
    catalog: Option<(CatalogKey, Arc<Vec<CatalogEntry>>)>,
    /// The graph built last.
    pub built: Tracked<Option<Arc<DepGraph>>>,
    /// The request to start, the newest one's number (an older one gives up), whether one
    /// is going.
    asked: Option<(PathBuf, Option<u32>)>,
    requests: Arc<AtomicU64>,
    pub building: bool,
    asks: Tracked<u64>,
}

impl GraphBuild {
    /// A model reading the project's sources through `sources`.
    pub fn new(sources: Arc<dyn Sources>) -> Self {
        Self {
            sources,
            queries: None,
            catalog: None,
            built: Tracked::default(),
            asked: None,
            requests: Arc::default(),
            building: false,
            asks: Tracked::default(),
        }
    }
}

/// A model before the module gave it the disk (it reads no source).
impl Default for GraphBuild {
    fn default() -> Self {
        Self::new(Arc::new(canvas_domain::Unwired))
    }
}

impl std::fmt::Debug for GraphBuild {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphBuild").field("building", &self.building).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum GraphMessage {
    /// The project to build from (a fresh snapshot each time the canvas is opened).
    Queries(Arc<dyn ProjectQueries>),
    /// The graph around file `focus` (the declaration at `line` to select).
    Request(PathBuf, Option<u32>),
    Built(u64, CatalogKey, Option<DepGraph>),
}

impl std::fmt::Debug for GraphMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Queries(_) => "Queries",
            Self::Request(..) => "Request",
            Self::Built(..) => "Built",
        })
    }
}

impl Model for GraphBuild {
    type Message = GraphMessage;
    const NAME: &'static str = "canvas-graph";

    fn apply(&mut self, message: GraphMessage, write: &mut Write) {
        match message {
            GraphMessage::Queries(queries) => self.queries = Some(queries),
            GraphMessage::Request(focus, line) => {
                self.asked = Some((focus, line));
                self.building = true;
                self.asks.update(write, |n| *n += 1);
            }
            GraphMessage::Built(number, key, graph) => {
                if number != self.requests.load(Ordering::Relaxed) {
                    return;
                }
                self.building = false;
                if let Some(graph) = graph {
                    self.catalog = Some((key, Arc::clone(&graph.catalog)));
                    self.built.set(write, Some(Arc::new(graph)));
                } else {
                    // Nothing built: the wait's end is still a change (the loader stops).
                    self.asks.update(write, |n| *n += 1);
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, GraphMessage>) {
        let Some((focus, line)) = self.asked.take() else { return };
        let Some(queries) = self.queries.clone() else {
            self.building = false;
            return;
        };
        let files = queries.file_list();
        let key = (Arc::as_ptr(&files) as usize, queries.generation());
        let catalog = self.catalog.as_ref().filter(|(k, _)| *k == key).map(|(_, c)| Arc::clone(c));
        let requests = Arc::clone(&self.requests);
        let sources = Arc::clone(&self.sources);
        let mine = requests.fetch_add(1, Ordering::Relaxed) + 1;
        let job = move || {
            let current = || requests.load(Ordering::Relaxed) == mine;
            let graph = build(Build { queries, sources, files, catalog, focus, line }, &current);
            GraphMessage::Built(mine, key, graph)
        };
        // A build that fell: nothing built, the wait over.
        run.start_or(Work::on(POOL), ("graph", mine), (job, GraphMessage::Built(mine, key, None)));
    }
}

/// A graph to build: the project, its files, the catalog kept (if it's still theirs), the
/// file to center on and the line to select.
struct Build {
    queries: Arc<dyn ProjectQueries>,
    sources: Arc<dyn Sources>,
    files: Arc<Vec<String>>,
    catalog: Option<Arc<Vec<CatalogEntry>>>,
    focus: PathBuf,
    line: Option<u32>,
}

/// The graph around `focus` (`None`: none for that file, or a newer request took its place,
/// as `current` tells).
fn build(asked: Build, current: &dyn Fn() -> bool) -> Option<DepGraph> {
    let Build { queries, sources, files, catalog, focus, line } = asked;
    if !current() {
        return None;
    }
    let started = std::time::Instant::now();
    let root = queries.root();
    let read = |path: &Path| sources.read(path);
    let list = |_: &Path| Vec::new();
    let language_of = |path: &Path| queries.language_of(path);
    let project = code_intelligence::Project {
        root: Some(&root),
        read: &read,
        list: &list,
        modified: &|_| None,
        levels: &[],
        languages: &[],
    };
    // A copy: building reads files from disk, and holding the index that long would
    // block the indexer.
    let index = queries.symbol_index();
    let rules = queries.source_rules();
    let graph = code_intelligence::build_graph(
        (&index, &project),
        (&files, &focus),
        (&language_of, &rules),
    );
    if !current() {
        return None;
    }
    let catalog = catalog
        .unwrap_or_else(|| Arc::new(code_intelligence::catalog(&index, (&root, &files), &rules)));
    drop(index);
    let mut graph = graph.filter(|_| current())?;
    graph.cursor_line = line;
    graph.catalog = catalog;
    tracing::debug!(files = graph.files.len(), edges = graph.edges.len(), elapsed = ?started.elapsed(), "dependency graph");
    Some(graph)
}

#[cfg(test)]
#[path = "../../tests/unit/application/graph_build.rs"]
mod tests;
