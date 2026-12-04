//! Fakes of the ports, for the tests of the module and its family (the `fakes` feature).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use code_intelligence::{ClassDiagram, SymbolHit, SymbolIndex, SymbolQuery};
use text_search::{Hit, SearchQuery};
use workbench_model::ProjectQueries;
use workspace::{FileFilter, PathQuery, PathResults};

/// A project of a few files, read from memory.
#[derive(Debug)]
pub struct Memory(pub Vec<(&'static str, String)>);

impl ProjectQueries for Memory {
    fn paths(&self, _: &PathQuery<'_>) -> PathResults {
        PathResults::default()
    }
    fn symbols(&self, _: &SymbolQuery<'_>) -> Vec<SymbolHit> {
        Vec::new()
    }
    fn text(&self, _: &SearchQuery) -> Vec<Hit> {
        Vec::new()
    }
    fn files(&self, filter: &FileFilter) -> Vec<PathBuf> {
        let files = self.0.iter().filter(|(p, _)| filter.accepts(p));
        files.map(|(p, _)| self.root().join(p)).collect()
    }
    fn class_diagram(&self, _: &str) -> Option<ClassDiagram> {
        None
    }
    fn root(&self) -> PathBuf {
        PathBuf::from("/p")
    }
    fn file_list(&self) -> Arc<Vec<String>> {
        Arc::default()
    }
    fn symbol_index(&self) -> SymbolIndex {
        SymbolIndex::default()
    }
    fn language_of(&self, _: &Path) -> String {
        String::new()
    }
    fn generation(&self) -> u64 {
        0
    }
    fn list_dir(&self, _: &Path) -> std::io::Result<Vec<workspace::DirEntry>> {
        Ok(Vec::new())
    }
    fn file_icon(&self, _: &str) -> (&'static str, String) {
        ("file", String::new())
    }
    fn read_source(&self, relative: &Path) -> Option<String> {
        let name = relative.to_string_lossy();
        self.0.iter().find(|(p, _)| *p == name).map(|(_, t)| t.clone())
    }
}
