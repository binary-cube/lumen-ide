//! A table's definition read from its SQL: its tokens, names, column clauses and checks.

/// A token of SQL text: what the scanner tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Token {
    /// A keyword or a bare name.
    Word,
    /// A quoted name (`"…"`, `` `…` ``, `[…]`).
    Quoted,
    /// A string (`'…'`).
    Text,
    Open,
    Close,
    Other,
}

/// `sql`'s tokens with their byte ranges (comments and spaces left out).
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
                out.push((Token::Text, start, i));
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
            b'(' => {
                i += 1;
                out.push((Token::Open, start, i));
            }
            b')' => {
                i += 1;
                out.push((Token::Close, start, i));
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

/// `sql` has the keyword `word` (outside strings, quotes and comments).
pub fn has_word(sql: &str, word: &str) -> bool {
    tokens(sql).iter().any(|&(t, s, e)| t == Token::Word && sql[s..e].eq_ignore_ascii_case(word))
}

/// The names `sql` mentions: its words and quoted names (unquoted).
pub fn names(sql: &str) -> impl Iterator<Item = String> + '_ {
    tokens(sql).into_iter().filter_map(move |(t, s, e)| match t {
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
    })
}

/// What a column's definition in a `CREATE TABLE` says beyond the pragmas: its collation
/// and a generated column's expression (as written).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColumnClause {
    pub name: String,
    pub collation: Option<String>,
    pub generated: Option<String>,
}

/// A name token's text, unquoted.
pub(super) fn unquote(sql: &str, (t, s, e): (Token, usize, usize)) -> Option<String> {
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

/// The columns' clauses of a `CREATE TABLE` (its table constraints left out): each
/// column's `COLLATE` and `[GENERATED ALWAYS] AS (…)`, at the definition's own level (not
/// inside a `CHECK` or a default).
pub fn column_clauses(sql: &str) -> Vec<ColumnClause> {
    let tokens = tokens(sql);
    // The definitions: what's between the first `(` and its `)`, split at its commas.
    let Some(open) = tokens.iter().position(|t| t.0 == Token::Open) else { return Vec::new() };
    let mut parts: Vec<Vec<(Token, usize, usize)>> = vec![Vec::new()];
    let mut depth = 0usize;
    for &token in &tokens[open + 1..] {
        match token.0 {
            Token::Open => depth += 1,
            Token::Close if depth == 0 => break,
            Token::Close => depth -= 1,
            Token::Other if depth == 0 && &sql[token.1..token.2] == "," => {
                parts.push(Vec::new());
                continue;
            }
            _ => {}
        }
        if let Some(part) = parts.last_mut() {
            part.push(token);
        }
    }
    let word = |t: &(Token, usize, usize), w: &str| {
        t.0 == Token::Word && sql[t.1..t.2].eq_ignore_ascii_case(w)
    };
    let mut clauses = Vec::new();
    for part in parts {
        let Some(first) = part.first() else { continue };
        if ["CONSTRAINT", "PRIMARY", "UNIQUE", "CHECK", "FOREIGN"].iter().any(|w| word(first, w)) {
            continue;
        }
        let Some(name) = unquote(sql, *first) else { continue };
        let mut clause = ColumnClause { name, ..ColumnClause::default() };
        let mut depth = 0usize;
        let mut i = 1;
        while i < part.len() {
            let token = part[i];
            match token.0 {
                Token::Open => depth += 1,
                Token::Close => depth = depth.saturating_sub(1),
                _ if depth > 0 => {}
                _ if word(&token, "COLLATE") => {
                    clause.collation = part.get(i + 1).and_then(|t| unquote(sql, *t));
                }
                _ if word(&token, "AS") && part.get(i + 1).is_some_and(|t| t.0 == Token::Open) => {
                    // The expression: up to its own `)`.
                    let mut inner = 0usize;
                    let mut j = i + 1;
                    while j < part.len() {
                        match part[j].0 {
                            Token::Open => inner += 1,
                            Token::Close => {
                                inner -= 1;
                                if inner == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                        j += 1;
                    }
                    let end = part.get(j).map_or(sql.len(), |t| t.1);
                    clause.generated = Some(sql[part[i + 1].2..end].trim().to_owned());
                    i = j + 1;
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
        clauses.push(clause);
    }
    clauses
}

/// The `CHECK` constraints of a `CREATE TABLE` (of its columns and of the table), their
/// expressions as written.
pub fn checks(sql: &str) -> Vec<String> {
    let tokens = tokens(sql);
    let mut checks = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < tokens.len() {
        let (t, s, e) = tokens[i];
        match t {
            Token::Open => depth += 1,
            Token::Close => depth = depth.saturating_sub(1),
            Token::Word
                if depth == 1
                    && sql[s..e].eq_ignore_ascii_case("CHECK")
                    && tokens.get(i + 1).is_some_and(|t| t.0 == Token::Open) =>
            {
                let open = tokens[i + 1];
                let mut inner = 0usize;
                let mut j = i + 1;
                while j < tokens.len() {
                    match tokens[j].0 {
                        Token::Open => inner += 1,
                        Token::Close => {
                            inner -= 1;
                            if inner == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                let end = tokens.get(j).map_or(sql.len(), |t| t.1);
                checks.push(sql[open.2..end].trim().to_owned());
                i = j + 1;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    checks
}
