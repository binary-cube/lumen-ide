//! Code templates as data: what a template is ([`TemplateData`]: its abbreviations, its
//! languages, where in them it applies, its body), the file they're written in (TOML, a
//! `[[template]]` table each: [`read`], [`write`]), the rules a template keeps
//! ([`TemplateData::problem`]), and the built-in ones a module brings ([`TemplatePack`],
//! checked wherever the modules meet). Who keeps and applies them is a module of its own;
//! a language only gives its pack, naming no one.

mod format;
mod nesting;

pub use format::{FormatError, read, write};
pub use nesting::{Open, Syntax, nesting};

/// The longest template file read (bytes).
pub const MAX_FILE: usize = 256 * 1024;
/// The most templates read from one file.
pub const MAX_IN_FILE: usize = 500;
/// The longest abbreviation (characters).
pub const MAX_ABBREVIATION: usize = 64;
/// The longest description kept (characters).
pub const MAX_DESCRIPTION: usize = 200;
/// The most abbreviations and languages a template names.
pub const MAX_NAMES: usize = 32;

/// A template, as written in its file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemplateData {
    /// Its identity (a UUID v4 given when it's made), apart from its abbreviations (it may be
    /// renamed); a built-in one may have none.
    pub id: Option<String>,
    /// What's written before Tab to put it (the first is the one shown).
    pub abbreviations: Vec<String>,
    pub description: String,
    /// The languages (ids: `html`, `php`) it's offered in; none: every one.
    pub languages: Vec<String>,
    /// Where in its language it applies (a place the language names: `text`, `class-body`);
    /// none: anywhere.
    pub context: Option<String>,
    /// Its text, in the snippets' syntax (`snippet_syntax`).
    pub body: String,
}

/// What keeps a template from being used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateProblem {
    /// No abbreviation.
    NoAbbreviation,
    /// An abbreviation that's empty, too long, or holds what can't be one (a space).
    BadAbbreviation(String),
    /// Too many abbreviations or languages.
    TooManyNames,
    /// Its body can't be read.
    Body(snippet_syntax::SyntaxError),
}

impl std::fmt::Display for TemplateProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoAbbreviation => write!(f, "no abbreviation"),
            Self::BadAbbreviation(a) => write!(f, "abbreviation {a:?} isn't valid"),
            Self::TooManyNames => write!(f, "more than {MAX_NAMES} abbreviations or languages"),
            Self::Body(e) => write!(f, "body, at byte {}: {:?}", e.at, e.kind),
        }
    }
}

impl TemplateData {
    /// What keeps it from being used, if anything (the first found).
    pub fn problem(&self) -> Option<TemplateProblem> {
        if self.abbreviations.is_empty() {
            return Some(TemplateProblem::NoAbbreviation);
        }
        if self.abbreviations.len() > MAX_NAMES || self.languages.len() > MAX_NAMES {
            return Some(TemplateProblem::TooManyNames);
        }
        if let Some(bad) = self.abbreviations.iter().find(|a| !valid_abbreviation(a)) {
            return Some(TemplateProblem::BadAbbreviation(bad.clone()));
        }
        snippet_syntax::parse(&self.body).err().map(TemplateProblem::Body)
    }

    /// Whether it's offered in `language` (or in every one).
    pub fn in_language(&self, language: &str) -> bool {
        self.languages.is_empty() || self.languages.iter().any(|l| l == language)
    }
}

/// An abbreviation: 1 to [`MAX_ABBREVIATION`] characters, letters, digits and `-_.:!@#`
/// (`doc`, `!`, `link:css`, `meta:vp`), nothing that ends a word in the text (a space).
pub fn valid_abbreviation(abbreviation: &str) -> bool {
    let count = abbreviation.chars().count();
    (1..=MAX_ABBREVIATION).contains(&count)
        && abbreviation
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '!' | '@' | '#'))
}

/// A variable a template's body may name (`$NAMESPACE`), contributed by a module (a framework:
/// the namespace from the project's autoload rules): its name and how its value is found
/// from what the editor already knows — no file read, nothing run.
#[derive(Debug, Clone, Copy)]
pub struct TemplateVariable {
    pub name: &'static str,
    pub value: fn(&VariableAt<'_>) -> Option<String>,
}

/// What a variable's value is found from: the file (none: not saved yet), its project's root,
/// the language at the cursor.
#[derive(Debug, Clone, Copy, Default)]
pub struct VariableAt<'a> {
    pub file: Option<&'a std::path::Path>,
    pub root: Option<&'a std::path::Path>,
    pub language: &'a str,
}

/// A module's built-in templates, as data: a TOML text of [`read`]'s format, contributed at
/// `activate`, read by whoever applies templates from the load (no module names another).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplatePack {
    /// Whose it is (the module's id), for the messages about it.
    pub module: &'static str,
    pub toml: &'static str,
}

impl TemplatePack {
    /// Its templates; those with a problem left out (its own test and the load's check say so).
    pub fn templates(&self) -> Vec<TemplateData> {
        read(self.toml).unwrap_or_default().into_iter().filter(|t| t.problem().is_none()).collect()
    }
}

/// A pack is read whole, every template usable, no abbreviation twice in one language.
impl extensions::Checked for TemplatePack {
    fn check(&self) -> Result<(), String> {
        let templates = read(self.toml).map_err(|e| format!("{}: {e}", self.module))?;
        let mut seen: Vec<(&str, &str, &str)> = Vec::new();
        for template in &templates {
            if let Some(problem) = template.problem() {
                let name = template.abbreviations.first().map_or("?", String::as_str);
                return Err(format!("{}: template {name:?}: {problem}", self.module));
            }
            let languages: Vec<&str> = if template.languages.is_empty() {
                vec!["*"]
            } else {
                template.languages.iter().map(String::as_str).collect()
            };
            let context = template.context.as_deref().unwrap_or("");
            for abbreviation in &template.abbreviations {
                for language in &languages {
                    let key = (abbreviation.as_str(), *language, context);
                    if seen.contains(&key) {
                        return Err(format!(
                            "{}: {abbreviation:?} twice in {language}",
                            self.module
                        ));
                    }
                    seen.push(key);
                }
            }
        }
        Ok(())
    }
}

extensions::checked!(TemplatePack);

/// A place in a language a template may be limited to (`class-body`): its id, written in the
/// templates' files, and the key of its name in the texts (its module's locales).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateContext {
    pub id: &'static str,
    pub name: &'static str,
}

/// The places most languages name, their names in the app's texts: a language takes those it
/// has, and names its own beside them if it has others.
pub mod places {
    use super::{Open, TemplateContext};

    /// A file's top level (outside every block).
    pub const TOP: TemplateContext = TemplateContext { id: "top", name: "template_context.top" };
    /// In a function's body or another block of statements.
    pub const STATEMENT: TemplateContext =
        TemplateContext { id: "statement", name: "template_context.statement" };
    /// In a type's body, among its members.
    pub const CLASS_BODY: TemplateContext =
        TemplateContext { id: "class-body", name: "template_context.class-body" };
    /// Inside parentheses or brackets.
    pub const EXPRESSION: TemplateContext =
        TemplateContext { id: "expression", name: "template_context.expression" };
    /// In a style rule's block, among its declarations.
    pub const DECLARATION: TemplateContext =
        TemplateContext { id: "declaration", name: "template_context.declaration" };
    /// In a page's text, between its tags.
    pub const TEXT: TemplateContext = TemplateContext { id: "text", name: "template_context.text" };
    /// Inside a tag, among its attributes.
    pub const TAG: TemplateContext = TemplateContext { id: "tag", name: "template_context.tag" };

    /// The places of a language of code with types (PHP, JavaScript).
    pub const CODE: &[TemplateContext] = &[TOP, STATEMENT, CLASS_BODY, EXPRESSION];

    /// The place of code nested in `open` (as [`super::nesting`] finds it): the top, a
    /// type's body, an expression, or a block's statements.
    pub fn of_code(open: &[Open]) -> &'static str {
        match open.last() {
            None => TOP.id,
            Some(Open::TypeBody) => CLASS_BODY.id,
            Some(Open::Paren | Open::Bracket) => EXPRESSION.id,
            Some(Open::Block) => STATEMENT.id,
        }
    }
}

/// What a language tells about its templates, contributed by its module as data: the places
/// it names (the cursor's told by [`crate::LanguageIntelligence::template_context`]) and the
/// languages whose templates it takes too, nearest first (TypeScript: JavaScript's; Twig:
/// HTML's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateLanguage {
    pub language: &'static str,
    /// A file of the language (`index.php`): its icon stands for the language where its
    /// templates are listed (the file icon set's, as the project's tree shows it).
    pub sample: &'static str,
    pub contexts: &'static [TemplateContext],
    pub parents: &'static [&'static str],
}

impl TemplateLanguage {
    /// The place `id` of the language, if it names it.
    pub fn context(&self, id: &str) -> Option<&TemplateContext> {
        self.contexts.iter().find(|c| c.id == id)
    }
}

/// A language's places have ids written as in a file (letters, digits, `-`), each once, and
/// it isn't its own parent.
impl extensions::Checked for TemplateLanguage {
    fn check(&self) -> Result<(), String> {
        for (i, context) in self.contexts.iter().enumerate() {
            let valid = !context.id.is_empty()
                && context.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
            if !valid || self.contexts[..i].iter().any(|c| c.id == context.id) {
                return Err(format!("{}: place {:?}", self.language, context.id));
            }
        }
        if self.parents.contains(&self.language) {
            return Err(format!("{}: its own parent", self.language));
        }
        Ok(())
    }
}

extensions::checked!(TemplateLanguage);

#[cfg(test)]
#[path = "../../tests/unit/templates.rs"]
mod tests;
