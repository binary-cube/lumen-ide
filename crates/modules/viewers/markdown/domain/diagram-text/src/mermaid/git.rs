//! `gitGraph`: commits (`id`, `tag`, `type`), branches (with their `order`), checkouts,
//! merges and cherry-picks, in the order they're written; `LR:` / `TB:` / `BT:`.

use super::{Direction, Error, Line, unquote};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Normal,
    Highlight,
    Reverse,
    Merge,
    CherryPick,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub branch: usize,
    pub parents: Vec<usize>,
    pub tag: Option<String>,
    pub kind: Kind,
    /// Its id was given (shown); otherwise it's made up (and not shown).
    pub named: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub order: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitGraph {
    pub direction: Direction,
    pub branches: Vec<Branch>,
    pub commits: Vec<Commit>,
}

/// `key: "value"` options of a statement.
fn options(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = s.trim();
    while let Some(colon) = rest.find(':') {
        let key = rest[..colon].trim().to_owned();
        let after = rest[colon + 1..].trim_start();
        let (value, next) = if let Some(q) = after.strip_prefix('"') {
            let end = q.find('"').unwrap_or(q.len());
            (q[..end].to_owned(), q.get(end + 1..).unwrap_or(""))
        } else {
            let end = after.find(char::is_whitespace).unwrap_or(after.len());
            (after[..end].to_owned(), &after[end..])
        };
        out.push((key, value));
        rest = next.trim_start();
    }
    out
}

/// The graph's direction, from its first line (`gitGraph TB:`): left to right unless it says.
fn direction_of(head: &str) -> Direction {
    match head.split_whitespace().nth(1).map(|d| d.trim_end_matches(':')) {
        Some("TB" | "TD") => Direction::Down,
        Some("BT") => Direction::Up,
        _ => Direction::Right,
    }
}

/// An option's value by its key (`id: "x"`).
fn option(opts: &[(String, String)], key: &str) -> Option<String> {
    opts.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

/// `branch name order: 2`: its name and its order.
fn branch_of(rest: &str) -> (String, Option<i32>) {
    let mut parts = rest.splitn(2, char::is_whitespace);
    let name = unquote(parts.next().unwrap_or_default()).to_owned();
    let order =
        option(&options(parts.next().unwrap_or_default()), "order").and_then(|v| v.parse().ok());
    (name, order)
}

pub(super) fn parse(head: Line<'_>, lines: &[Line<'_>]) -> Result<GitGraph, Error> {
    let mut g = GitGraph { direction: direction_of(head.text), ..GitGraph::default() };
    g.branches.push(Branch { name: "main".into(), order: None });
    let mut current = 0;
    // Each branch's last commit.
    let mut heads: Vec<Option<usize>> = vec![None];
    for line in lines {
        let t = line.text.trim();
        if t.is_empty() {
            continue;
        }
        let word = t.split_whitespace().next().unwrap_or_default();
        let rest = t[word.len()..].trim();
        let find = |g: &GitGraph, name: &str| g.branches.iter().position(|b| b.name == name);
        match word {
            "commit" => {
                let opts = options(rest);
                let kind = match option(&opts, "type").as_deref() {
                    Some("HIGHLIGHT") => Kind::Highlight,
                    Some("REVERSE") => Kind::Reverse,
                    _ => Kind::Normal,
                };
                let (id, tag) = (option(&opts, "id"), option(&opts, "tag"));
                let parents = heads[current].into_iter().collect();
                push((&mut g, &mut heads), (current, parents), (id, tag, kind));
            }
            "branch" => {
                let (name, order) = branch_of(rest);
                if name.is_empty() || find(&g, &name).is_some() {
                    return Err(Error::unexpected(line));
                }
                g.branches.push(Branch { name, order });
                heads.push(heads[current]);
                current = g.branches.len() - 1;
            }
            "checkout" | "switch" => {
                current = find(&g, unquote(rest)).ok_or_else(|| Error::unexpected(line))?;
            }
            "merge" => {
                let mut parts = rest.splitn(2, char::is_whitespace);
                let name = unquote(parts.next().unwrap_or_default());
                let other = find(&g, name).ok_or_else(|| Error::unexpected(line))?;
                let opts = options(parts.next().unwrap_or_default());
                let (id, tag) = (option(&opts, "id"), option(&opts, "tag"));
                let parents = heads[current].into_iter().chain(heads[other]).collect();
                push((&mut g, &mut heads), (current, parents), (id, tag, Kind::Merge));
            }
            "cherry-pick" => {
                let opts = options(rest);
                let picked = option(&opts, "id").ok_or_else(|| Error::unexpected(line))?;
                let source = g
                    .commits
                    .iter()
                    .position(|c| c.id == picked)
                    .ok_or_else(|| Error::unexpected(line))?;
                let tag = option(&opts, "tag");
                let parents = heads[current].into_iter().chain([source]).collect();
                push(
                    (&mut g, &mut heads),
                    (current, parents),
                    (Some(format!("{picked}'")), tag, Kind::CherryPick),
                );
            }
            _ => return Err(Error::unexpected(line)),
        }
    }
    Ok(g)
}

fn push(
    (g, heads): (&mut GitGraph, &mut [Option<usize>]),
    (branch, parents): (usize, Vec<usize>),
    (id, tag, kind): (Option<String>, Option<String>, Kind),
) {
    let n = g.commits.len();
    let named = id.is_some();
    let id = id.unwrap_or_else(|| format!("{n}"));
    g.commits.push(Commit { id, branch, parents, tag, kind, named });
    heads[branch] = Some(n);
}

#[cfg(test)]
#[path = "../../tests/unit/mermaid/git.rs"]
mod tests;
