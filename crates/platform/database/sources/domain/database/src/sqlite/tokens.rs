//! SQLite's definitions read as tokens: names, quoted or not, qualified.

use super::*;

/// A token of SQL text, as far as the rebuild reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Token {
    /// A keyword or a bare name.
    Word,
    /// A quoted name (`"…"`, `` `…` ``, `[…]`).
    Quoted,
    /// Anything else (strings, numbers, punctuation): never a name.
    Other,
}

/// `sql`'s tokens with their byte ranges (spaces and comments left out, strings one token).
pub(super) fn tokens(sql: &str) -> Vec<(Token, usize, usize)> {
    let b = sql.as_bytes();
    let closing = |from: usize, quote: u8| -> usize {
        let mut i = from;
        while i < b.len() {
            if b[i] == quote {
                // A quote doubled is one quote, inside.
                if b.get(i + 1) == Some(&quote) {
                    i += 2;
                    continue;
                }
                return i + 1;
            }
            i += 1;
        }
        b.len()
    };
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 0x80;
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let start = i;
        match c {
            b'\'' => {
                i = closing(i + 1, c);
                out.push((Token::Other, start, i));
            }
            b'"' | b'`' => {
                i = closing(i + 1, c);
                out.push((Token::Quoted, start, i));
            }
            b'[' => {
                i = b[i..].iter().position(|&c| c == b']').map_or(b.len(), |at| i + at + 1);
                out.push((Token::Quoted, start, i));
            }
            b'-' if b.get(i + 1) == Some(&b'-') => {
                i = b[i..].iter().position(|&c| c == b'\n').map_or(b.len(), |at| i + at + 1);
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i = sql[i + 2..].find("*/").map_or(b.len(), |at| i + 2 + at + 2);
            }
            c if c.is_ascii_whitespace() => i += 1,
            c if word(c) => {
                while i < b.len() && word(b[i]) {
                    i += 1;
                }
                out.push((Token::Word, start, i));
            }
            _ => {
                i += 1;
                out.push((Token::Other, start, i));
            }
        }
    }
    out
}

/// A name token's text, unquoted.
pub(super) fn unquoted(sql: &str, (t, s, e): (Token, usize, usize)) -> Option<String> {
    match t {
        Token::Word => Some(sql[s..e].to_owned()),
        Token::Quoted if e - s >= 2 => {
            let inner = &sql[s + 1..e - 1];
            Some(match sql.as_bytes()[s] {
                b'"' => inner.replace("\"\"", "\""),
                b'`' => inner.replace("``", "`"),
                _ => inner.to_owned(),
            })
        }
        _ => None,
    }
}

/// `sql` names `name` (a word or a quoted name, any case; never inside a string).
pub fn names(sql: &str, name: &str) -> bool {
    tokens(sql).into_iter().filter_map(|t| unquoted(sql, t)).any(|n| n.eq_ignore_ascii_case(name))
}

/// `sql` (a `CREATE INDEX`, `CREATE TRIGGER` or `CREATE VIEW` as `sqlite_schema` keeps it,
/// its schema left out) made in `schema`: its object's name qualified. Unchanged for the
/// main database.
pub fn qualified(sql: &str, schema: Option<&str>) -> Result<String, DbError> {
    let Some(schema) = schema else { return Ok(sql.to_owned()) };
    let refused = || DbError::Unsupported(format!("making `{sql}` in {schema}"));
    let tokens = tokens(sql);
    let word = |at: usize, w: &str| {
        tokens
            .get(at)
            .is_some_and(|&(t, s, e)| t == Token::Word && sql[s..e].eq_ignore_ascii_case(w))
    };
    if !word(0, "CREATE") {
        return Err(refused());
    }
    let mut at = 1;
    if word(at, "UNIQUE") {
        at += 1;
    }
    if !(word(at, "INDEX") || word(at, "TRIGGER") || word(at, "VIEW")) {
        return Err(refused());
    }
    at += 1;
    if word(at, "IF") && word(at + 1, "NOT") && word(at + 2, "EXISTS") {
        at += 3;
    }
    let Some(&(t, start, _)) = tokens.get(at) else { return Err(refused()) };
    // Already qualified (`name` followed by a dot): as it is.
    if t == Token::Other
        || tokens.get(at + 1).is_some_and(|&(t, s, e)| t == Token::Other && &sql[s..e] == ".")
    {
        return Err(refused());
    }
    Ok(format!("{}{}.{}", &sql[..start], Sqlite.quote_identifier(schema)?, &sql[start..]))
}
