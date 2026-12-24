//! The tables a statement's scope names, read off its tokens.

use super::*;

/// What's in scope at `offset` of one statement (`statement`: its tokens; `all`: the
/// text's, to tell whether the cursor is inside a string or a comment).
pub fn scope(
    (text, statement, all): (&str, &[Token], &[Token]),
    (offset, flavor): (usize, Flavor),
) -> QueryScope {
    let offset = offset.min(text.len());
    // Inside a string, a comment, a body, a number, a parameter: nothing.
    if inside_a_literal(all, offset) {
        return QueryScope {
            expect: Expect::Nothing,
            replace: offset..offset,
            ..QueryScope::default()
        };
    }
    let ends_here = |t: &Token| {
        t.start < offset
            && offset <= t.end
            && matches!(t.kind, TokenKind::Word | TokenKind::QuotedIdent)
    };
    // The word being typed (the hole), and the statement's other significant tokens.
    let typed = all.iter().find(|t| ends_here(t)).copied();
    let (replace, prefix, quoted) = match typed {
        Some(t) => {
            let raw = &text[t.start..offset];
            let quoted = t.kind == TokenKind::QuotedIdent;
            let inner = if quoted {
                raw.trim_start_matches(['"', '`', '[']).trim_start_matches("U&").to_owned()
            } else {
                raw.to_owned()
            };
            (t.start..offset, inner, quoted)
        }
        None => (offset..offset, String::new(), false),
    };
    let (sig, hole) = with_hole(statement, (typed, replace.start));
    let mut scan = Scan::new((text, sig), flavor, hole);
    scan.run();
    let mut out = scan.result(offset);
    out.replace = replace;
    out.prefix = prefix;
    out.quoted = quoted;
    out
}

/// Whether `offset` is inside a string, a comment, a body, a number or a parameter (at its
/// end too when it runs to the end of the line, or is left open).
fn inside_a_literal(all: &[Token], offset: usize) -> bool {
    let inside = all.iter().find(|t| {
        (t.start < offset && offset < t.end)
            || (t.start < offset
                && t.end == offset
                && (t.unterminated
                    || matches!(
                        t.kind,
                        TokenKind::LineComment | TokenKind::Number | TokenKind::Parameter(_)
                    )))
    });
    if let Some(t) = inside
        && matches!(
            t.kind,
            TokenKind::LineComment
                | TokenKind::BlockComment
                | TokenKind::String(_)
                | TokenKind::DollarBody
                | TokenKind::Number
                | TokenKind::Parameter(_)
        )
    {
        return true;
    }
    false
}

/// The statement's significant tokens without the word typed (`typed`), a hole put where
/// it was (at `hole_at`), and the hole's place among them.
fn with_hole(statement: &[Token], (typed, hole_at): (Option<Token>, usize)) -> (Vec<Token>, usize) {
    let mut sig: Vec<Token> = Vec::with_capacity(statement.len() / 2 + 2);
    let mut hole = None;
    for &t in statement.iter().filter(|t| !t.is_trivia()) {
        if Some(t) == typed {
            continue;
        }
        if hole.is_none() && t.start >= hole_at {
            hole = Some(sig.len());
            sig.push(Token {
                kind: TokenKind::Punct,
                start: hole_at,
                end: hole_at,
                unterminated: false,
            });
        }
        sig.push(t);
    }
    let hole = hole.unwrap_or_else(|| {
        sig.push(Token {
            kind: TokenKind::Punct,
            start: hole_at,
            end: hole_at,
            unterminated: false,
        });
        sig.len() - 1
    });
    (sig, hole)
}
