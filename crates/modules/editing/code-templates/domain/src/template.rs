//! A template as kept: its data (`code_intelligence::templates::TemplateData`), where it's from
//! and its body already read, so applying it parses nothing.

use std::sync::Arc;

use code_intelligence::templates::{self, TemplateData};

/// Where a template is kept; the later ones win over the earlier (the project's over the
/// global ones over the built-in ones).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// Brought by a module (a language's pack): read only.
    BuiltIn,
    /// The user's, for every project (the config folder's).
    Global,
    /// The project's own (its data folder's, shared through its repository if the team wants).
    Project,
}

/// A usable template: its data, where it's from (its file's name, for a built-in one its
/// module's id), and its body read.
#[derive(Debug, Clone)]
pub struct Template {
    pub scope: Scope,
    pub origin: String,
    pub data: TemplateData,
    pub body: Arc<snippet_syntax::Body>,
}

impl Template {
    /// `data` from `origin` in `scope`, if it has no problem.
    pub fn new(data: TemplateData, (scope, origin): (Scope, &str)) -> Option<Self> {
        if data.problem().is_some() {
            return None;
        }
        let body = snippet_syntax::parse(&data.body).ok()?;
        Some(Self { scope, origin: origin.to_owned(), data, body: Arc::new(body) })
    }
}

/// What's wrong in a file of templates: its name, the line (1-based; 0: the whole file) and
/// what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileProblem {
    pub file: String,
    pub line: usize,
    pub message: String,
}

/// The templates of a place's files (`(file name, text)`, in their order), and what's wrong in
/// them: a broken file or template is left out, the others kept.
pub fn read_scope(scope: Scope, files: &[(String, String)]) -> (Vec<Template>, Vec<FileProblem>) {
    let mut kept = Vec::new();
    let mut problems = Vec::new();
    for (file, text) in files {
        let read = match templates::read(text) {
            Ok(read) => read,
            Err(e) => {
                problems.push(FileProblem { file: file.clone(), line: e.line, message: e.message });
                continue;
            }
        };
        for data in read {
            if let Some(problem) = data.problem() {
                let line = line_of(text, &data);
                let message = problem.to_string();
                problems.push(FileProblem { file: file.clone(), line, message });
                continue;
            }
            kept.extend(Template::new(data, (scope, file)));
        }
    }
    (kept, problems)
}

/// The line its first abbreviation is written on (0: not found).
fn line_of(text: &str, data: &TemplateData) -> usize {
    let Some(name) = data.abbreviations.first() else { return 0 };
    let quoted = format!("\"{name}\"");
    text.find(&quoted).map_or(0, |at| text[..at].matches('\n').count() + 1)
}
