//! The templates' file: TOML, a `[[template]]` table each. Read tolerantly (fields it doesn't
//! know are let be, a description put on one line), written stably (the same fields in the
//! same order, the body as a block of lines when it can be), so a file goes through the
//! editor and Git unchanged.

use serde::Deserialize;

use super::{MAX_DESCRIPTION, MAX_FILE, MAX_IN_FILE, TemplateData};

/// Why a file can't be read: where (its line, 1-based; 0: the whole file) and what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    template: Vec<Written>,
}

#[derive(Deserialize)]
struct Written {
    id: Option<String>,
    #[serde(default)]
    abbreviations: Vec<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    languages: Vec<String>,
    context: Option<String>,
    #[serde(default)]
    body: String,
}

/// The templates of a file's `text`, in its order (at most [`MAX_IN_FILE`]).
pub fn read(text: &str) -> Result<Vec<TemplateData>, FormatError> {
    if text.len() > MAX_FILE {
        return Err(FormatError { line: 0, message: format!("longer than {MAX_FILE} bytes") });
    }
    let file: File = toml::from_str(text).map_err(|e| FormatError {
        line: e.span().map_or(0, |s| text[..s.start.min(text.len())].matches('\n').count() + 1),
        message: e.message().to_owned(),
    })?;
    if file.template.len() > MAX_IN_FILE {
        let message = format!("more than {MAX_IN_FILE} templates");
        return Err(FormatError { line: 0, message });
    }
    Ok(file.template.into_iter().map(tidy).collect())
}

/// What's read, made safe to show: names on one line without controls, a description too.
fn tidy(written: Written) -> TemplateData {
    let name = |s: String| kernel::Text::of(s).one_line().without_invisible().into_string();
    TemplateData {
        id: written.id.map(name),
        abbreviations: written.abbreviations.into_iter().map(name).collect(),
        description: kernel::Text::of(written.description)
            .one_line()
            .without_invisible()
            .limit(MAX_DESCRIPTION)
            .into_string(),
        languages: written.languages.into_iter().map(name).collect(),
        context: written.context.map(name).filter(|c| !c.is_empty()),
        body: written.body,
    }
}

/// `templates` as a file's text.
pub fn write(templates: &[TemplateData]) -> String {
    let mut out = String::new();
    for (i, template) in templates.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str("[[template]]\n");
        if let Some(id) = &template.id {
            out.push_str(&format!("id = {}\n", quoted(id)));
        }
        out.push_str(&format!("abbreviations = {}\n", list(&template.abbreviations)));
        if !template.description.is_empty() {
            out.push_str(&format!("description = {}\n", quoted(&template.description)));
        }
        if !template.languages.is_empty() {
            out.push_str(&format!("languages = {}\n", list(&template.languages)));
        }
        if let Some(context) = &template.context {
            out.push_str(&format!("context = {}\n", quoted(context)));
        }
        out.push_str(&format!("body = {}\n", block(&template.body)));
    }
    out
}

/// A string as TOML writes it (quoted, escaped).
fn quoted(text: &str) -> String {
    toml::Value::String(text.to_owned()).to_string()
}

fn list(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|i| quoted(i)).collect();
    format!("[{}]", quoted.join(", "))
}

/// A body as a block of its own lines (`'''`, taken as written) when nothing in it would end
/// or bend the block; quoted otherwise.
fn block(body: &str) -> String {
    let literal = !body.contains("'''")
        && !body.ends_with('\'')
        && !body.chars().any(|c| c.is_control() && c != '\n' && c != '\t');
    if literal { format!("'''\n{body}'''") } else { quoted(body) }
}
