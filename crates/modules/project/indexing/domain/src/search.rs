//! A project search's rules: what it's asked (the text, the folder, the mask, whether meanings
//! count) and what it finds (the files' text, the files and folders by name), through the
//! project's queries (the host's port): a `name:line` finds the files by name at that line;
//! the files whose own name has every letter typed come first; a folder keeps the search in
//! it.

use text_search::{SearchQuery, Strategy};
use workbench_model::ProjectQueries;
use workspace::{FileMatch, PathQuery};

/// The folders listed above the files.
const FOLDERS: usize = 6;
/// The files whose name matches, listed first.
const NAMED: usize = 4;
/// The files listed for `name:line`.
const FILES: usize = 20;

/// What a search is asked: the field's text, the folder it's kept in, the mask, whether
/// meanings are searched too.
#[derive(Debug, Clone, Default)]
pub struct Asked {
    pub query: String,
    pub scope: Option<String>,
    pub mask: String,
    pub semantic: bool,
}

/// What a search found: the files' text, the files and folders by name.
#[derive(Debug, Clone, Default)]
pub struct Searched {
    pub results: Vec<text_search::Hit>,
    pub named: Vec<FileMatch>,
    pub folders: Vec<FileMatch>,
}

/// A file found by its name for `name:line`, as a result at that line (its badge shows it).
pub fn at_line(path: String, line: u32) -> text_search::Hit {
    text_search::Hit { path, start_line: line, end_line: line, preview: String::new(), score: 0.0 }
}

/// The files' text and the folders' names searched as `asked` says (on a worker).
pub fn search(queries: &dyn ProjectQueries, asked: &Asked) -> Searched {
    let Asked { query, scope, mask, semantic } = asked;
    let mask = workspace::FileMask::parse(mask);
    let inside = |path: &str| scope.as_deref().is_none_or(|s| path.starts_with(s));
    // A file: in the folder and of the mask's.
    let taken = |path: &str| inside(path) && mask.accepts(path);
    // `User.php:12`: the name is searched (the files by it, at that line).
    let (name, place) = workspace::split_location(query);
    let results = if query.is_empty() {
        // Opened: the text index read ahead of the first letter typed.
        queries.text(&SearchQuery::new(String::new(), 1));
        Vec::new()
    } else if let Some((line, _)) = place {
        let files = queries.paths(&PathQuery { text: name, folders: 0, files: FILES * 4 });
        let files = files.files.into_iter().filter(|f| taken(&f.path)).take(FILES);
        files.map(|file| at_line(file.path, line)).collect()
    } else {
        let mut search = SearchQuery::new(query.clone(), 50);
        if !semantic {
            search.strategy = Strategy::Lexical;
        }
        search.paths = scope.iter().cloned().collect();
        let mut hits = queries.text(&search);
        hits.retain(|hit| mask.accepts(&hit.path));
        hits
    };
    // By name (not at a line): the files whose own name has every letter typed, in order
    // (`api.doc.json`, `apidoc`) — or, typed as a path, its last part — and the folders; at
    // most FOLDERS rows of both.
    let (named, folders) = if name.is_empty() || place.is_some() {
        (Vec::new(), Vec::new())
    } else {
        // In a folder, more are asked for: those outside it are left out.
        let more = if scope.is_some() { 8 } else { 1 };
        let query = PathQuery { text: name, folders: FOLDERS * more, files: NAMED * 4 * more };
        let found = queries.paths(&query);
        // A path typed (`docs/guide.md`): its folders are matched in the file's path (the
        // search finds only files whose path has every letter), its last part in the name.
        let own = name.rsplit('/').next().unwrap_or(name);
        let letters = own.chars().filter(|c| !c.is_whitespace()).count();
        let named: Vec<_> = found
            .files
            .into_iter()
            .filter(|m| letters > 0 && m.name_positions.len() == letters && taken(&m.path))
            .take(NAMED)
            .collect();
        let room = FOLDERS.saturating_sub(named.len()).max(2);
        let folders = found.folders.into_iter().filter(|m| inside(&m.path));
        (named, folders.take(room).collect())
    };
    Searched { results, named, folders }
}
