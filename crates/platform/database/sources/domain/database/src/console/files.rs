//! The consoles' files: which can be attached, where they are kept, named and identified.

use super::*;

/// The attached SQL files' list, in the project's own folder (39n).
pub const SQL_FILES: &str = "sql-files.toml";

/// The extensions of the SQL files a source can be attached to (the `sql` language's).
pub const SQL_EXTENSIONS: &[&str] = &["sql", "ddl", "pgsql", "psql"];

/// `path` as a SQL file of the project at `root` a source can be attached to: inside the
/// project (never in its own folder — a console's file is a console), with a SQL
/// extension. Its path relative to `root`, else `None`.
pub fn attachable(root: &Path, path: &Path) -> Option<PathBuf> {
    let relative = path.strip_prefix(root).ok()?;
    let mut parts = relative.components();
    let first = parts.next()?;
    if first.as_os_str() == kernel::brand::PROJECT_DIR
        || !relative.components().all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return None;
    }
    let sql = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SQL_EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)));
    let named = path.file_stem().is_some_and(|s| !s.is_empty());
    (sql && named).then(|| relative.to_path_buf())
}

/// The folder consoles are kept in, inside the project's own folder.
pub const DIR: &str = "consoles";

/// The consoles' list's file, in [`DIR`].
pub const LIST_FILE: &str = "consoles.toml";

/// Where the consoles of the project at `root` are kept.
pub fn folder(root: &Path) -> PathBuf {
    kernel::paths::project_data(root).join(DIR)
}

/// A console's file relative to the project's own folder: `consoles/<source>/<name>.sql`
/// (no `[`, `:` or anything Windows refuses in a name: the name is the console's).
pub fn relative_file(source: DataSourceId, name: &str) -> PathBuf {
    Path::new(DIR).join(source.to_string()).join(format!("{name}.sql"))
}

/// Which source's console `path` is, and its name, when it's a console's file of the
/// project at `root` (`consoles/<source>/<name>.sql` in its own folder); `None` otherwise.
pub fn identify(root: &Path, path: &Path) -> Option<(DataSourceId, String)> {
    let rest = path.strip_prefix(folder(root)).ok()?;
    let mut parts = rest.components();
    let source = DataSourceId::parse(parts.next()?.as_os_str().to_str()?)?;
    let file = Path::new(parts.next()?.as_os_str());
    if parts.next().is_some() {
        return None;
    }
    let sql =
        file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("sql"));
    let name = file.file_stem()?.to_str()?;
    (sql && !name.is_empty()).then(|| (source, name.to_owned()))
}

/// A new console's name among `taken` (a source's): `console`, then `console_1`, `console_2`…
pub fn next_name<'a>(taken: impl IntoIterator<Item = &'a str>) -> String {
    let taken: Vec<String> = taken.into_iter().map(str::to_lowercase).collect();
    if !taken.iter().any(|t| t == "console") {
        return "console".to_owned();
    }
    (1..).map(|n| format!("console_{n}")).find(|n| !taken.contains(n)).unwrap_or_default()
}

/// Why a console can't be given a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    /// A character no file name may have on some system (`/ \ : * ? " < > |`, a control
    /// one), or a name ending in a dot or a space (Windows drops them).
    Invalid(char),
    /// One of Windows' reserved names (`CON`, `NUL`, `COM1`…).
    Reserved,
    TooLong,
    /// Another console of the source has it (any case: the same file on Windows / macOS).
    Taken,
}

/// The most characters a console's name has.
pub const NAME_MAX: usize = 80;

/// `name` (typed, trimmed) as a console of a source whose others are named `taken`: the name
/// its file is given (`<name>.sql`, `.sql` typed dropped), or why it can't be.
pub fn check_name<'a>(
    name: &str,
    taken: impl IntoIterator<Item = &'a str>,
) -> Result<String, NameProblem> {
    let mut name = name.trim();
    if name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".sql") {
        name = name[..name.len() - 4].trim_end();
    }
    if name.is_empty() {
        return Err(NameProblem::Empty);
    }
    if let Some(c) = name.chars().find(|c| c.is_control() || r#"/\:*?"<>|"#.contains(*c)) {
        return Err(NameProblem::Invalid(c));
    }
    // Neither hidden (`.x`) nor ending in a dot (Windows drops it).
    if let Some(c) =
        [name.chars().next(), name.chars().last()].into_iter().flatten().find(|c| *c == '.')
    {
        return Err(NameProblem::Invalid(c));
    }
    if name.chars().count() > NAME_MAX {
        return Err(NameProblem::TooLong);
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        return Err(NameProblem::Reserved);
    }
    let lower = name.to_lowercase();
    if taken.into_iter().any(|t| t.to_lowercase() == lower) {
        return Err(NameProblem::Taken);
    }
    Ok(name.to_owned())
}
