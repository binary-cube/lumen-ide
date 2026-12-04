//! The canvas's graph, built by the module itself: from the project's queries (a copy of
//! the declarations' index, the files, their languages), on a thread of its own (`graph`),
//! the catalog of what can be jumped to kept while the files don't change. A newer request
//! makes an older one give up. Its state is a model ([`GraphBuild`]).

use std::path::PathBuf;
use std::sync::Arc;

use code_intelligence::DepGraph;
use reactive::{Seen, Store};
use workbench_model::ProjectQueries;

use crate::application::graph_build::{GraphBuild, GraphMessage};

/// What a canvas opens with: the project's queries, and the file (and line) to center on.
#[derive(Clone)]
pub struct CanvasStart {
    pub queries: Arc<dyn ProjectQueries>,
    pub focus: Option<(PathBuf, Option<u32>)>,
}

impl std::fmt::Debug for CanvasStart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CanvasStart").field("focus", &self.focus).finish_non_exhaustive()
    }
}

/// The graph as the canvas asks for it: its model ([`GraphBuild`]) and the graph last taken.
#[derive(Default)]
pub struct Builder {
    store: Store<GraphBuild>,
    seen: Seen,
}

impl std::fmt::Debug for Builder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Builder").field("building", &self.is_building()).finish()
    }
}

impl Builder {
    /// A builder reading the project's sources through `sources` (the module's infrastructure).
    pub fn new(sources: Arc<dyn canvas_domain::Sources>) -> Self {
        Self { store: Store::new(GraphBuild::new(sources)), seen: Seen::default() }
    }

    fn tell(&mut self, message: GraphMessage) {
        self.store.send(message);
        self.store.drain();
    }

    /// The project to build from (a fresh snapshot each time the canvas is opened).
    pub fn set_queries(&mut self, queries: Arc<dyn ProjectQueries>) {
        self.tell(GraphMessage::Queries(queries));
    }

    /// Who to wake when a graph is ready (known at the first paint).
    pub fn set_waker(&self, waker: Option<kernel::Wake>) {
        self.store.set_waker(&waker);
    }

    pub fn is_building(&self) -> bool {
        self.store.model().building
    }

    /// Builds the graph around file `focus` (the declaration at `line` to select), in the
    /// background; an older request still going on gives up.
    pub fn request(&mut self, focus: PathBuf, line: Option<u32>) {
        self.tell(GraphMessage::Request(focus, line));
    }

    /// The graph built meanwhile, if one is ready (its catalog kept for the next).
    pub fn poll(&mut self) -> Option<Arc<DepGraph>> {
        self.store.drain();
        if !self.seen.changed(self.store.model().built.stamp()) {
            return None;
        }
        self.store.model().built.get().clone()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/graph.rs"]
mod tests;
