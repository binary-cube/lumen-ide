//! The variables a template's body may name, as a registry of strategies: each name says how
//! its value is found from where the template is put (the file, the project, the language)
//! and the clock — never a file read, nothing run. The built-in ones are the module's; others
//! come from the load (`TemplateVariable`, a framework's). A value is found only when the body
//! names it.

use std::path::Path;

use code_intelligence::ExpandAt;
use code_intelligence::templates::{TemplateVariable, VariableAt};

/// How a variable's value is found where a template is put.
type Value = fn(&ExpandAt<'_>) -> Option<String>;

/// The built-in variables, each a strategy (a name and how its value is found).
const BUILT_IN: &[(&str, Value)] = &[
    ("FILE_NAME", |at| name(at.file?.file_name()?)),
    ("FILE_BASE", |at| name(at.file?.file_stem()?)),
    ("DIRECTORY", |at| name(at.file?.parent()?.file_name()?)),
    ("RELATIVE_PATH", |at| relative(at.file?, at.root?)),
    ("PROJECT_NAME", |at| name(at.root?.file_name()?)),
    ("LANGUAGE", |at| Some(at.language.to_owned())),
    ("LINE", |at| Some(at.line.to_string())),
    ("SELECTION", |at| at.selection.map(str::to_owned)),
    ("CLIPBOARD", |at| at.clipboard?.0.text()),
    ("INDENT", |at| Some(at.unit.to_owned())),
    ("DATE", |_| Some(chrono::Local::now().format("%Y-%m-%d").to_string())),
    ("TIME", |_| Some(chrono::Local::now().format("%H:%M").to_string())),
    ("YEAR", |_| Some(chrono::Local::now().format("%Y").to_string())),
    ("MONTH", |_| Some(chrono::Local::now().format("%m").to_string())),
    ("DAY", |_| Some(chrono::Local::now().format("%d").to_string())),
    ("UUID", |_| Some(kernel::id::uuid_text(kernel::id::new_uuid()))),
];

/// The built-in variables' names, for whoever lists them (the templates' window).
pub fn built_in_names() -> impl Iterator<Item = &'static str> {
    BUILT_IN.iter().map(|(name, _)| *name)
}

fn name(part: &std::ffi::OsStr) -> Option<String> {
    Some(part.to_string_lossy().into_owned())
}

/// The file's path from the project's root, with `/` between its parts on every system.
fn relative(file: &Path, root: &Path) -> Option<String> {
    let parts: Vec<String> = file
        .strip_prefix(root)
        .ok()?
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(parts.join("/"))
}

/// The variables' values where a template is put: the built-in ones, then those contributed.
#[derive(Debug)]
pub struct Resolver<'a> {
    pub at: &'a ExpandAt<'a>,
    pub contributed: &'a [TemplateVariable],
}

impl snippet_syntax::Variables for Resolver<'_> {
    fn value(&self, wanted: &str) -> Option<String> {
        if let Some((_, value)) = BUILT_IN.iter().find(|(name, _)| *name == wanted) {
            return value(self.at);
        }
        let variable = self.contributed.iter().find(|v| v.name == wanted)?;
        let at = VariableAt { file: self.at.file, root: self.at.root, language: self.at.language };
        (variable.value)(&at)
    }
}

/// The page an example is written for (the templates' manager's preview).
const SAMPLE_ROOT: &str = "/site";
const SAMPLE_FILE: &str = "/site/pages/index.html";
/// The text an example surrounds.
const SAMPLE_SELECTION: &str = "selection";

/// `body` written out as an example, in `language`, with `contributed` variables: the values
/// of a page `index.html` in `site/pages`, today's date, a text chosen to surround.
pub fn sample(
    body: &snippet_syntax::Body,
    (language, unit): (&str, &str),
    contributed: &[TemplateVariable],
) -> snippet_syntax::Rendered {
    let at = ExpandAt {
        language,
        unit,
        file: Some(Path::new(SAMPLE_FILE)),
        root: Some(Path::new(SAMPLE_ROOT)),
        line: 1,
        selection: Some(SAMPLE_SELECTION),
        ..ExpandAt::default()
    };
    let resolver = Resolver { at: &at, contributed };
    snippet_syntax::render(body, &resolver, snippet_syntax::Indent { line: "", unit })
}

#[cfg(test)]
#[path = "../tests/unit/variables.rs"]
mod tests;
