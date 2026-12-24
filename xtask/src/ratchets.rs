//! Lists that only shrink (plan 123a): what the code does that the rules say it shouldn't,
//! counted per file. Each rule has its list of the files that did it before
//! (`xtask/data/ratchets/<name>.txt`, `path count` a line); `check-deps` refuses a file not
//! listed that starts doing it, a listed one doing it more, and a listed one doing it less
//! but still listed at its old count: the list follows the code down, so what's been fixed
//! can't come back unseen. A file fixed whole is taken off its list.
//!
//! `cargo xtask work-census --write-ratchets` writes every list from the code as it is.

use std::collections::BTreeMap;

use crate::app_sources::{Source, code_of};

/// Where the lists are, from the workspace's root.
pub const FOLDER: &str = "xtask/data/ratchets";

/// The lines a function's body may have.
pub const FUNCTION_LINES: usize = 80;

/// A rule counted per file: its name (its list's), which files it looks at, what it counts and
/// what to do instead.
pub struct Ratchet {
    pub name: &'static str,
    pub applies: fn(&str) -> bool,
    pub count: fn(&str) -> usize,
    pub advice: &'static str,
}

/// Every rule.
pub const RULES: &[Ratchet] = &[
    Ratchet {
        name: "long-functions",
        applies: any_source,
        count: long_functions,
        advice: "a function past 80 lines is split by the parts it does (a drawing by what it \
                 draws, an orchestration by its steps)",
    },
    Ratchet {
        name: "pen-destructured",
        applies: any_source,
        count: pen_destructured,
        advice: "a `&mut Pen` lends itself (`f(pen)`, `pen.layer`, `pen.text`): never \
                 destructured to be built again",
    },
    Ratchet {
        name: "literal-sizes",
        applies: module_or_app,
        count: literal_sizes,
        advice: "a size is a token (`space::*`, `radius::*`, `ds::type_scale::*`) or a named \
                 `const` with its unit, never a number in `px(…)`, `ui_font(…)`, `with_alpha(…)`",
    },
    Ratchet {
        name: "same-type-tuples",
        applies: any_source,
        count: same_type_tuples,
        advice: "two flags or two texts are a named struct (or an enum for a bool), never a \
                 tuple whose order the caller must remember (`(true, false)`)",
    },
    Ratchet {
        name: "string-errors-in-ports",
        applies: domain_source,
        count: string_errors,
        advice: "a port fails with a typed failure (`kernel::Failure`), translated by its \
                 module, never a `String`",
    },
    Ratchet {
        name: "data-downcasts",
        applies: any_source,
        count: data_downcasts,
        advice: "what a view is given comes by a named method of its contract, or read with \
                 `ui_components::Given`, never a chain of `downcast_ref`",
    },
    Ratchet {
        name: "drawing-outside-views",
        applies: module_crate_outside_views,
        count: drawing,
        advice: "a module draws only in its `src/views/`",
    },
    Ratchet {
        name: "disk-in-module-crate",
        applies: module_crate,
        count: disk_questions,
        advice: "a module asks the disk only through its `infra/` (a port in its `domain/`); a \
                 view's answer comes by `Deferred` or its model",
    },
    Ratchet {
        name: "wide-structs",
        applies: any_source,
        count: wide_structs,
        advice: "a struct past 40 fields keeps what goes together as a part of its own (a type \
                 with its fields and methods: `Completion`, `Toasts`), never more loose fields",
    },
    Ratchet {
        name: "process-wide-statics",
        applies: any_source,
        count: process_wide,
        advice: "a project's state goes in `PerProject` / `ProjectData`, a module's in the \
                 module: a new process-wide static is refused even with its comment",
    },
];

/// Every source under `src/`, its tests aside.
fn any_source(path: &str) -> bool {
    path.contains("/src/") && !path.contains("/tests/")
}

/// A module's or the app's source.
fn module_or_app(path: &str) -> bool {
    any_source(path) && (path.starts_with("modules/") || path.starts_with("app/"))
}

/// A `domain/` crate's source (a module's family or a shared capability's).
fn domain_source(path: &str) -> bool {
    any_source(path) && path.contains("/domain/")
}

/// A module's own crate (not its family's `domain/` or `infra/`, nor its group's `shared/`).
fn module_crate(path: &str) -> bool {
    let Some(folder) = path.split("/src/").next() else { return false };
    any_source(path)
        && folder.starts_with("modules/")
        && !folder.contains("/domain")
        && !folder.contains("/infra")
        && !folder.contains("/shared/")
}

/// A module's own crate, outside its `src/views/`.
fn module_crate_outside_views(path: &str) -> bool {
    module_crate(path) && !path.contains("/src/views/")
}

/// The lines of `text` without comments, a trailing test module out.
fn code(text: &str) -> Vec<&str> {
    let text = text.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
    text.lines().map(code_of).collect()
}

/// The braces of a line of code that open and close blocks: those in a string (`"{"`) or a
/// character literal (`'{'`) don't.
pub fn braces(line: &str) -> (usize, usize) {
    let bytes = line.as_bytes();
    let (mut open, mut close, mut quoted, mut escaped) = (0, 0, false, false);
    for (i, &b) in bytes.iter().enumerate() {
        let in_char = i > 0 && bytes[i - 1] == b'\'' && bytes.get(i + 1) == Some(&b'\'');
        match b {
            b'"' if !escaped && !in_char => quoted = !quoted,
            b'{' if !quoted && !in_char => open += 1,
            b'}' if !quoted && !in_char => close += 1,
            _ => {}
        }
        escaped = b == b'\\' && !escaped;
    }
    (open, close)
}

/// How many functions of `text` have a body past [`FUNCTION_LINES`].
pub fn long_functions(text: &str) -> usize {
    let lines = code(text);
    let mut found = 0;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at].trim_start();
        if !opens_function(line) {
            at += 1;
            continue;
        }
        // From the line with its `{` to the one closing it.
        let Some(start) = (at..lines.len()).find(|&i| braces(lines[i]).0 > 0) else { break };
        if (at..start).any(|i| lines[i].trim_end().ends_with(';')) {
            at += 1; // a declaration without a body (a trait's)
            continue;
        }
        let mut depth = 0usize;
        let mut end = start;
        for (i, l) in lines.iter().enumerate().skip(start) {
            let (open, close) = braces(l);
            depth += open;
            depth = depth.saturating_sub(close);
            end = i;
            if depth == 0 {
                break;
            }
        }
        if end - start > FUNCTION_LINES {
            found += 1;
        }
        at = start + 1;
    }
    found
}

/// The line declares a function (`fn`, `pub fn`, `pub(crate) async fn`…).
fn opens_function(line: &str) -> bool {
    let mut rest = line;
    for word in ["pub(crate) ", "pub(super) ", "pub ", "const ", "async ", "unsafe "] {
        rest = rest.strip_prefix(word).unwrap_or(rest);
    }
    rest.starts_with("fn ")
}

/// How many times `text` destructures a lent pen (`let Pen { layer, .. } = pen.lend();`),
/// to build it again for every part it hands on.
pub fn pen_destructured(text: &str) -> usize {
    code(text)
        .iter()
        .filter(|l| {
            let l = l.trim_start();
            (l.starts_with("let Pen {") || l.starts_with("let ScenePen {")) && l.contains(".lend()")
        })
        .count()
}

/// How many sizes `text` writes as a number.
pub fn literal_sizes(text: &str) -> usize {
    let starts_number = |s: &str| {
        let s = s.trim_start().trim_start_matches('-');
        s.starts_with(|c: char| c.is_ascii_digit())
    };
    code(text)
        .iter()
        .map(|l| {
            ["px(", "ui_font(", "with_alpha("]
                .iter()
                .map(|call| {
                    l.match_indices(call)
                        .filter(|(i, _)| {
                            // A call of its own (`px(`, not `to_px(`).
                            let before = l[..*i].chars().last();
                            !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                                && starts_number(&l[i + call.len()..])
                        })
                        .count()
                })
                .sum::<usize>()
        })
        .sum()
}

/// How many parameters of `text`'s functions are tuples of flags or texts twice or more
/// (`(bool, bool)`, `(&str, &str)`): what a caller writes as `(true, false)` and must remember
/// the order of. A pair of numbers (`(x, mid)`, `(x0, x1)`) is a coordinate, named in its
/// pattern, and isn't counted.
pub fn same_type_tuples(text: &str) -> usize {
    const PRIMITIVES: &[&str] = &["bool", "&str"];
    let mut found = 0;
    for line in code(text) {
        let Some(i) = line.find("fn ") else { continue };
        if !opens_function(line.trim_start()) {
            continue;
        }
        let Some(open) = line[i..].find('(').map(|o| o + i) else { continue };
        let params = &line[open + 1..];
        for part in params.split(": (").skip(1) {
            let Some(inner) = part.split(')').next() else { continue };
            let types: Vec<&str> = inner.split(',').map(str::trim).collect();
            if types.len() >= 2
                && PRIMITIVES.contains(&types[0])
                && types.iter().all(|t| *t == types[0])
            {
                found += 1;
            }
        }
    }
    found
}

/// How many results of `text` fail with a `String` (`Result<T, String>`: its last argument at
/// its own depth; a map of texts, `HashMap<String, String>`, isn't one).
pub fn string_errors(text: &str) -> usize {
    code(text).iter().map(|l| results_failing_with_text(l)).sum()
}

/// The `Result<…, String>` of a line.
fn results_failing_with_text(line: &str) -> usize {
    let mut found = 0;
    let mut rest = line;
    while let Some(at) = rest.find("Result<") {
        let inside = &rest[at + "Result<".len()..];
        let (mut depth, mut last) = (0usize, 0usize);
        let mut end = None;
        for (i, c) in inside.char_indices() {
            match c {
                '<' | '(' => depth += 1,
                '>' | ')' if depth == 0 => {
                    end = Some(i);
                    break;
                }
                '>' | ')' => depth -= 1,
                ',' if depth == 0 => last = i + 1,
                _ => {}
            }
        }
        let Some(end) = end else { break };
        if inside[last..end].trim() == "String" && last > 0 {
            found += 1;
        }
        rest = &inside[end..];
    }
    found
}

/// How many `downcast_ref` / `downcast_mut` of `text` read what a view was given past the
/// first: one type read is plain (`let Some(x) = data.downcast_ref::<X>() else { return }`), a
/// chain of them is what `ui_components::Given` replaces.
pub fn data_downcasts(text: &str) -> usize {
    if !text.contains("fn set_data") {
        return 0;
    }
    let all: usize = code(text)
        .iter()
        .map(|l| l.matches(".downcast_ref::<").count() + l.matches(".downcast_mut::<").count())
        .sum();
    all.saturating_sub(1)
}

/// How many lines of `text` draw (a pen, a layer's quads, a view's paint).
pub fn drawing(text: &str) -> usize {
    code(text)
        .iter()
        .filter(|l| {
            ["ViewerPaint", "Pen<'", "Quad {", "draw_text(", "draw_icon("]
                .iter()
                .any(|d| l.contains(d))
        })
        .count()
}

/// How many questions `text` puts to the disk.
pub fn disk_questions(text: &str) -> usize {
    const ASKED: &[&str] = &[
        ".exists()",
        ".is_file()",
        ".is_dir()",
        "std::fs::",
        ".metadata()",
        ".canonicalize()",
        "read_dir(",
    ];
    code(text).iter().map(|l| ASKED.iter().filter(|a| l.contains(*a)).count()).sum()
}

/// The fields a struct may have before what goes together is a part of its own.
pub const STRUCT_FIELDS: usize = 40;

/// How many fields `text`'s structs have past [`STRUCT_FIELDS`] (summed over its structs).
pub fn wide_structs(text: &str) -> usize {
    let lines = code(text);
    let mut found = 0;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at].trim_start();
        let opens = line
            .trim_start_matches("pub(crate) ")
            .trim_start_matches("pub(super) ")
            .trim_start_matches("pub ")
            .starts_with("struct ")
            && line.trim_end().ends_with('{');
        if !opens {
            at += 1;
            continue;
        }
        // Its fields: the lines at depth one that name one (`name: Type`).
        let mut depth = 0usize;
        let mut fields = 0usize;
        for l in &lines[at..] {
            let before = depth;
            let (open, close) = braces(l);
            depth += open;
            depth = depth.saturating_sub(close);
            let t = l.trim_start().trim_start_matches("pub(crate) ").trim_start_matches("pub ");
            let named = t.split_once(':').is_some_and(|(n, _)| {
                !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
            if before == 1 && named {
                fields += 1;
            }
            at += 1;
            if depth == 0 {
                break;
            }
        }
        found += fields.saturating_sub(STRUCT_FIELDS);
    }
    found
}

/// How many statics of `text` say they're the process's.
pub fn process_wide(text: &str) -> usize {
    let source = Source { path: String::new(), text: text.to_owned() };
    crate::statics::statics(&source).iter().filter(|(_, marked)| *marked).count()
}

/// The list of `rule` (`path count` a line; `#` comments).
pub fn read_listed(text: &str) -> BTreeMap<String, usize> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (path, count) = l.rsplit_once(' ')?;
            Some((path.to_owned(), count.parse().ok()?))
        })
        .collect()
}

/// What `rule` counts in `sources` now, by file (none: not there).
pub fn counted(rule: &Ratchet, sources: &[Source]) -> BTreeMap<String, usize> {
    sources
        .iter()
        .filter(|s| (rule.applies)(&s.path))
        .map(|s| (s.path.clone(), (rule.count)(&s.text)))
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// The list of `rule` written from the code as it is.
pub fn list_now(rule: &Ratchet, sources: &[Source]) -> String {
    let mut text = format!(
        "# {}: the files doing it before plan 123, by count. The list only shrinks.\n",
        rule.name
    );
    for (path, n) in counted(rule, sources) {
        text.push_str(&format!("{path} {n}\n"));
    }
    text
}

/// The list of `rule` brought down to the code: each listed file at what it does now when
/// that's less, the fixed ones taken off. Never a file added or a count raised: what grew
/// stays refused.
pub fn lowered(rule: &Ratchet, sources: &[Source], listed: &BTreeMap<String, usize>) -> String {
    let now = counted(rule, sources);
    let mut text = format!(
        "# {}: the files doing it before plan 123, by count. The list only shrinks.\n",
        rule.name
    );
    for (path, &before) in listed {
        let n = now.get(path).copied().unwrap_or(0).min(before);
        if n > 0 {
            text.push_str(&format!("{path} {n}\n"));
        }
    }
    text
}

/// What breaks `rule` in `sources` against its list.
pub fn violations(
    rule: &Ratchet,
    sources: &[Source],
    listed: &BTreeMap<String, usize>,
) -> Vec<String> {
    let now = counted(rule, sources);
    let list = format!("{FOLDER}/{}.txt", rule.name);
    let mut found = Vec::new();
    for (path, &n) in &now {
        match listed.get(path) {
            None => found.push(format!("{path}: {n} new ({}): {}", rule.name, rule.advice)),
            Some(&before) if n > before => {
                found.push(format!("{path}: {n}, {before} before ({}): {}", rule.name, rule.advice))
            }
            Some(&before) if n < before => {
                found.push(format!("{path}: {n} now, listed at {before}: write {n} in {list}"))
            }
            Some(_) => {}
        }
    }
    for path in listed.keys().filter(|p| !now.contains_key(*p)) {
        found.push(format!("{path}: done ({}): take it off {list}", rule.name));
    }
    found
}

/// What breaks every rule in `sources`, the lists read under `root`.
pub fn all_violations(root: &std::path::Path, sources: &[Source]) -> Vec<String> {
    RULES
        .iter()
        .flat_map(|rule| {
            let path = root.join(FOLDER).join(format!("{}.txt", rule.name));
            let listed = read_listed(&std::fs::read_to_string(path).unwrap_or_default());
            violations(rule, sources, &listed)
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/ratchets.rs"]
mod tests;
