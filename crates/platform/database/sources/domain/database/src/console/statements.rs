//! What a console runs: its statements planned, their parameters asked and bound, in the dialect of its source.

use super::*;

/// A statement to run: its text, where it is in the document, what it does, and — its
/// parameters given values ([`bind_statements`]) — the text sent with them written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedStatement {
    /// As written in the document (what its marks and the history keep).
    pub text: String,
    /// Where it is in the document (bytes).
    pub range: Range<usize>,
    pub kind: StatementKind,
    /// Its parameters' values written in, and how the text sent maps back to the document
    /// (`None`: it's sent as written).
    pub bound: Option<sql::Bound>,
}

impl PlannedStatement {
    pub fn writes(&self) -> bool {
        self.kind.writes()
    }

    /// The text sent to the engine: its values written in, else as written.
    pub fn sent(&self) -> &str {
        self.bound.as_ref().map_or(&self.text, |b| &b.text)
    }

    /// How a position in [`PlannedStatement::sent`] goes back to the document (an engine's
    /// error placed in the user's text).
    pub fn map(&self) -> sql::BindMap {
        self.bound.as_ref().map_or_else(|| sql::BindMap::plain(self.range.start), |b| b.map.clone())
    }
}

/// A parameter a run asks a value for: its name, as written the first time (`:status`, `$1`,
/// `?`), and how many places use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedParam {
    pub name: sql::ParamName,
    pub label: String,
    pub uses: usize,
}

/// The parameters of `statements` (each once, in the order they first appear; a `?` is
/// numbered within its statement, so the first `?` of two statements is one parameter), as
/// `styles` reads them.
pub fn parameters(
    statements: &[PlannedStatement],
    flavor: Flavor,
    styles: &sql::ParamStyles,
) -> Vec<AskedParam> {
    let mut out: Vec<AskedParam> = Vec::new();
    for statement in statements {
        let tokens = sql::lex(&statement.text, flavor);
        for p in sql::params(&statement.text, &tokens, styles) {
            let label =
                p.places.first().map_or_else(String::new, |r| statement.text[r.clone()].to_owned());
            match out.iter_mut().find(|a| a.name == p.name) {
                Some(asked) => asked.uses += p.places.len(),
                None => out.push(AskedParam { name: p.name, label, uses: p.places.len() }),
            }
        }
    }
    out
}

/// `statements` (planned from `document`) with their parameters' `values` written in by
/// `dialect` (each statement's map back to the document kept); one without parameters is
/// sent as written. A parameter without a value is an error, never a silent `NULL`.
pub fn bind_statements(
    (document, statements): (&str, &[PlannedStatement]),
    (flavor, styles): (Flavor, &sql::ParamStyles),
    (values, dialect): (
        &std::collections::HashMap<sql::ParamName, sql::ParamValue>,
        &dyn crate::Dialect,
    ),
) -> Result<Vec<PlannedStatement>, sql::BindError> {
    statements
        .iter()
        .map(|statement| {
            let tokens = sql::lex(&statement.text, flavor);
            let mut params = sql::params(&statement.text, &tokens, styles);
            if params.is_empty() {
                return Ok(PlannedStatement { bound: None, ..statement.clone() });
            }
            // Their places in the document (the statement's text is the document's there).
            let start = statement.range.start;
            for p in &mut params {
                for place in &mut p.places {
                    *place = place.start + start..place.end + start;
                }
            }
            let bound = if document.get(statement.range.clone()) == Some(statement.text.as_str()) {
                sql::bind((document, statement.range.clone()), (&params, values), dialect)?
            } else {
                // The document changed meanwhile: bound over the statement's own text, its
                // places from its start.
                let mut own = params.clone();
                for p in &mut own {
                    for place in &mut p.places {
                        *place = place.start - start..place.end - start;
                    }
                }
                let mut bound =
                    sql::bind((&statement.text, 0..statement.text.len()), (&own, values), dialect)?;
                bound.map.start = start;
                bound
            };
            Ok(PlannedStatement { bound: Some(bound), ..statement.clone() })
        })
        .collect()
}

/// The dialect of `flavor`'s engine, before a session gives its own (a value written in, a
/// query wrapped).
pub fn dialect_for(flavor: Flavor) -> Arc<dyn crate::Dialect> {
    match flavor {
        Flavor::Sqlite => Arc::new(crate::sqlite::Sqlite),
        Flavor::Postgres { version } => Arc::new(
            version.map_or_else(crate::postgres::Postgres::default, crate::postgres::Postgres::new),
        ),
        Flavor::MySql => Arc::new(crate::mysql::MySql::default()),
        Flavor::Generic => Arc::new(crate::GenericSql),
    }
}

/// What "Run" does for a document, its selection and its cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunPlan {
    /// These statements, in order.
    Run(Vec<PlannedStatement>),
    /// None is under the cursor: which one (every statement of the document)?
    Choose(Vec<PlannedStatement>),
    /// Nothing to run (an empty document, a selection of comments).
    Nothing,
}

/// What [`plan`] reads a document by.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlanInput<'a> {
    pub text: &'a str,
    /// The selection (bytes), if one isn't empty.
    pub selection: Option<Range<usize>>,
    pub cursor: usize,
    pub mode: RunMode,
    pub flavor: Flavor,
    pub options: SplitOptions,
}

/// What runs for `input`: in [`RunMode::Playground`], the statements of the selection, else
/// the one under the cursor (none there: the choice of every one); in [`RunMode::Script`],
/// every statement of the selection, else of the document.
pub fn plan(input: &PlanInput<'_>) -> RunPlan {
    let text = input.text;
    let selection = input
        .selection
        .clone()
        .filter(|r| r.start < r.end && r.end <= text.len())
        .filter(|r| text.is_char_boundary(r.start) && text.is_char_boundary(r.end));
    // The selection's statements, their places back in the document.
    if let Some(range) = selection {
        let statements = statements_of(&text[range.clone()], input, range.start);
        return if statements.is_empty() { RunPlan::Nothing } else { RunPlan::Run(statements) };
    }
    let parsed = sql::parse(text, input.flavor, &input.options);
    let all = |parsed: &sql::Parsed| -> Vec<PlannedStatement> {
        parsed.statements.iter().map(|s| planned((text, parsed), (s, 0), input.flavor)).collect()
    };
    if parsed.statements.is_empty() {
        return RunPlan::Nothing;
    }
    match input.mode {
        RunMode::Script => RunPlan::Run(all(&parsed)),
        RunMode::Playground => {
            let cursor = input.cursor.min(text.len());
            match sql::statement_at(text, &parsed.statements, cursor) {
                Some(s) => RunPlan::Run(vec![planned((text, &parsed), (s, 0), input.flavor)]),
                None => RunPlan::Choose(all(&parsed)),
            }
        }
    }
}

/// The statements of `text` (a part of the document starting at `offset`).
pub(super) fn statements_of(
    text: &str,
    input: &PlanInput<'_>,
    offset: usize,
) -> Vec<PlannedStatement> {
    let parsed = sql::parse(text, input.flavor, &input.options);
    parsed.statements.iter().map(|s| planned((text, &parsed), (s, offset), input.flavor)).collect()
}

pub(super) fn planned(
    (text, parsed): (&str, &sql::Parsed),
    (s, offset): (&sql::StatementSpan, usize),
    flavor: Flavor,
) -> PlannedStatement {
    let kind = sql::classify(text, parsed.tokens_of(s), flavor);
    PlannedStatement {
        text: s.text(text).to_owned(),
        range: s.range.start + offset..s.range.end + offset,
        kind,
        bound: None,
    }
}

/// The first statement of `statements` a read-only source refuses (one that may write: an
/// unknown one counts), if any.
pub fn refused(statements: &[PlannedStatement], read_only: bool) -> Option<usize> {
    if !read_only {
        return None;
    }
    statements.iter().position(PlannedStatement::writes)
}

/// The first line of `text` cut to `max` characters (with "…"), for lists and logs.
pub fn summary(text: &str, max: usize) -> String {
    let line = kernel::text::one_line(text);
    match line.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.into_owned(),
    }
}
