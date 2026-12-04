//! A function's data in a DTO (asked 2026-12-01: "almost always a DTO"): a function taking
//! more than [`MOST`] arguments besides `self` takes a named struct (or a few small tuples of
//! what belongs together) instead. Those there before were listed by file
//! (`xtask/data/long-signatures.txt`, `path count`), the list only shrinking; it is empty now,
//! so any such function is refused. Clippy's own limit (`too_many_arguments`, 7) stays the
//! hard one.
//!
//! A signature fixed from outside (a system's callback, a C function declared, a method of
//! another crate's trait) can't change: a comment `// a foreign signature: <why>` right above
//! it leaves it out — above an `extern … {` block, every function in it.

use std::collections::BTreeMap;

use crate::app_sources::{Source, code_of};

/// The list of those from before, from the workspace's root.
pub const LISTED: &str = "xtask/data/long-signatures.txt";

/// The arguments a function may take besides `self`.
pub const MOST: usize = 3;

/// Whether a source is a test's (not looked at: a test's helpers may take what they like).
fn is_test(path: &str) -> bool {
    path.contains("/tests/") || path.contains("/benches/")
}

/// The comment that leaves a signature fixed from outside out of the count.
pub const FOREIGN: &str = "// a foreign signature:";

/// The source's code: comments out, a trailing test module out, the functions marked
/// [`FOREIGN`] out.
fn code(text: &str) -> String {
    let text = text.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
    let code = text.lines().map(code_of).collect::<Vec<_>>().join("\n");
    without_foreign(text, &code)
}

/// `code` (the lines of `text`, comments out) with the functions marked [`FOREIGN`] in
/// `text` hidden: the next `fn` after the mark, or every one of an `extern … {` block.
fn without_foreign(text: &str, code: &str) -> String {
    let mut lines: Vec<String> = code.lines().map(str::to_owned).collect();
    let marks = text.lines().enumerate().filter(|(_, l)| l.trim_start().starts_with(FOREIGN));
    for (mark, _) in marks {
        let opens_block = |l: &str| l.contains("extern") && l.trim_end().ends_with('{');
        let Some(next) =
            (mark + 1..lines.len()).find(|&i| lines[i].contains("fn ") || opens_block(&lines[i]))
        else {
            continue;
        };
        let block = !lines[next].contains("fn ") && opens_block(&lines[next]);
        let mut depth = 0usize;
        for line in lines.iter_mut().skip(next) {
            let has_fn = line.contains("fn ");
            *line = line.replace("fn ", "f_ ");
            if !block {
                if has_fn {
                    break;
                }
                continue;
            }
            depth += line.matches('{').count();
            depth = depth.saturating_sub(line.matches('}').count());
            if depth == 0 {
                break;
            }
        }
    }
    lines.join("\n")
}

/// How many arguments each `fn` of `code` takes besides `self`, in order.
pub fn arities(code: &str) -> Vec<usize> {
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(i) = code[at..].find("fn ").map(|i| i + at) {
        at = i + 3;
        // A word of its own (`fn`, not `myfn `).
        if i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_') {
            continue;
        }
        let Some(open) = params_start(code, at) else { continue };
        let Some((args, end)) = params(code, open) else { continue };
        at = end;
        found.push(args);
    }
    found
}

/// Where a function's `(` is: after its name and its generics (`<…>`, nested).
fn params_start(code: &str, from: usize) -> Option<usize> {
    let rest = &code[from..];
    let name = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    if name == 0 {
        return None;
    }
    let mut depth = 0usize;
    for (i, c) in rest[name..].char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            '(' if depth == 0 => return Some(from + name + i),
            c if depth == 0 && !c.is_whitespace() => return None,
            _ => {}
        }
    }
    None
}

/// The arguments between `(` at `open` and its `)`, besides `self`, and where it ends.
fn params(code: &str, open: usize) -> Option<(usize, usize)> {
    let mut depth = 0usize;
    let mut parts: Vec<String> = vec![String::new()];
    for (i, c) in code[open..].char_indices() {
        match c {
            '(' | '[' | '{' | '<' => {
                depth += 1;
                if depth > 1 {
                    parts.last_mut()?.push(c);
                }
            }
            ')' | ']' | '}' | '>' => {
                // `->` inside an argument (`impl Fn() -> T`): not a closing.
                if c == '>' && code[..open + i].ends_with('-') {
                    parts.last_mut()?.push(c);
                    continue;
                }
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let args = parts
                        .iter()
                        .map(|p| p.trim())
                        .filter(|p| !p.is_empty() && !is_self(p))
                        .count();
                    return Some((args, open + i + 1));
                }
                parts.last_mut()?.push(c);
            }
            ',' if depth == 1 => parts.push(String::new()),
            c => parts.last_mut()?.push(c),
        }
    }
    None
}

/// `self`, `&self`, `&mut self`, `mut self`, `&'a self`, `self: …`.
fn is_self(param: &str) -> bool {
    let p = param.trim_start_matches('&').trim_start();
    let p = p.strip_prefix('\'').map_or(p, |r| r.split_once(' ').map_or(r, |(_, rest)| rest));
    let p = p.trim_start().strip_prefix("mut ").unwrap_or(p.trim_start());
    p == "self" || p.starts_with("self:") || p.starts_with("self :")
}

/// How many functions of each source take more than [`MOST`] (paths from `crates/`).
pub fn long(sources: &[Source]) -> BTreeMap<String, usize> {
    sources
        .iter()
        .filter(|s| !is_test(&s.path))
        .filter_map(|s| {
            let n = arities(&code(&s.text)).into_iter().filter(|a| *a > MOST).count();
            (n > 0).then(|| (s.path.clone(), n))
        })
        .collect()
}

/// The list read (`path count` a line; `#` comments).
pub fn read_listed(text: &str) -> BTreeMap<String, usize> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (path, n) = l.rsplit_once(' ')?;
            Some((path.to_owned(), n.parse().ok()?))
        })
        .collect()
}

/// What breaks the rule: one more than listed (or a new file with one), one fewer (the list
/// follows it down).
pub fn violations(sources: &[Source], listed: &BTreeMap<String, usize>) -> Vec<String> {
    let now = long(sources);
    let mut found = Vec::new();
    for (path, &n) in &now {
        let before = listed.get(path).copied().unwrap_or(0);
        if n > before {
            found.push(format!(
                "{path}: {} function(s) more taking over {MOST} arguments: pass a DTO (a named \
                 struct) instead (code.md)",
                n - before
            ));
        }
    }
    for (path, &before) in listed {
        let n = now.get(path).copied().unwrap_or(0);
        if n < before {
            found.push(format!("{path}: {n} now, listed at {before}: write {n} in {LISTED}"));
        }
    }
    found
}

/// The list as the sources are now (to start it).
pub fn list_now(sources: &[Source]) -> String {
    let mut text = format!(
        "# Functions taking over {MOST} arguments besides self, by file (`path count`, from \
         crates/): there before the rule (2026-12-01); the list only shrinks.\n"
    );
    for (path, n) in long(sources) {
        text.push_str(&format!("{path} {n}\n"));
    }
    text
}

#[cfg(test)]
#[path = "../tests/unit/signatures.rs"]
mod tests;
