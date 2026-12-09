//! Reading a body: a small recursive descent over its characters, each `${` opening a piece
//! read up to its own `}`.

use std::ops::Range;

use crate::{Body, ErrorKind, MAX_BODY, MAX_DEPTH, MAX_PLACES, Piece, SyntaxError};

/// The largest place number read.
const MAX_NUMBER: u32 = 9_999;

/// `text` read as a body, or what's wrong in it first.
pub fn parse(text: &str) -> Result<Body, SyntaxError> {
    if text.len() > MAX_BODY {
        return Err(SyntaxError { at: MAX_BODY, kind: ErrorKind::TooLong });
    }
    let mut reader = Reader { text, at: 0, counted: 0, spans: Vec::new() };
    let (pieces, _) = reader.pieces((0, false))?;
    Ok(Body { pieces })
}

/// Where a place, a choice or a variable is written in a body (an editor colors them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    /// Its bytes in the text, from its `$` through its end.
    pub range: Range<usize>,
    /// A place's or a choice's number; `None`: a variable.
    pub number: Option<u32>,
}

/// Where `text`'s places, choices and variables are written (those inside another too), in
/// the order they start; as far as it can be read when it can't all be.
pub fn spans(text: &str) -> Vec<Span> {
    let mut reader = Reader {
        text: &text[..text.floor_char_boundary(MAX_BODY)],
        at: 0,
        counted: 0,
        spans: Vec::new(),
    };
    let _ = reader.pieces((0, false));
    let mut spans = reader.spans;
    spans.sort_by_key(|s| s.range.start);
    spans
}

/// Where the reading is.
struct Reader<'a> {
    text: &'a str,
    /// The byte read next.
    at: usize,
    /// Places, choices and variables read so far.
    counted: usize,
    /// Where each was written.
    spans: Vec<Span>,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn eat(&mut self, c: char) -> bool {
        let here = self.peek() == Some(c);
        if here {
            self.at += c.len_utf8();
        }
        here
    }

    fn error(&self, at: usize, kind: ErrorKind) -> SyntaxError {
        SyntaxError { at, kind }
    }

    /// Pieces up to the end, or (`nested`: inside a `${…}`) up to its `}`, taken; and
    /// whether that `}` came.
    fn pieces(
        &mut self,
        (depth, nested): (usize, bool),
    ) -> Result<(Vec<Piece>, bool), SyntaxError> {
        let mut pieces = Vec::new();
        let mut text = String::new();
        let flush = |text: &mut String, pieces: &mut Vec<Piece>| {
            if !text.is_empty() {
                pieces.push(Piece::Text(std::mem::take(text)));
            }
        };
        loop {
            let start = self.at;
            let Some(c) = self.bump() else {
                flush(&mut text, &mut pieces);
                return Ok((pieces, false));
            };
            match c {
                '\\' => match self.peek() {
                    Some(next @ ('$' | '}' | '\\')) => {
                        self.at += 1;
                        text.push(next);
                    }
                    _ => text.push('\\'),
                },
                '}' if nested => {
                    flush(&mut text, &mut pieces);
                    return Ok((pieces, true));
                }
                '$' => match self.dollar(start, depth)? {
                    Some(piece) => {
                        flush(&mut text, &mut pieces);
                        let number = match &piece {
                            Piece::Place { number, .. } | Piece::Choice { number, .. } => {
                                Some(*number)
                            }
                            _ => None,
                        };
                        self.spans.push(Span { range: start..self.at, number });
                        pieces.push(piece);
                    }
                    None => text.push('$'),
                },
                c => text.push(c),
            }
        }
    }

    /// What follows a `$` at `start` (`None`: a plain `$`, as in `$ 5`).
    fn dollar(&mut self, start: usize, depth: usize) -> Result<Option<Piece>, SyntaxError> {
        if let Some(number) = self.number(start)? {
            self.count(start)?;
            return Ok(Some(Piece::Place { number, default: Vec::new() }));
        }
        if !self.eat('{') {
            let name = self.name();
            if name.is_empty() {
                return Ok(None);
            }
            self.count(start)?;
            return Ok(Some(variable_or_end(name)));
        }
        if depth + 1 > MAX_DEPTH {
            return Err(self.error(start, ErrorKind::TooDeep));
        }
        self.count(start)?;
        if let Some(number) = self.number(start)? {
            if self.eat('}') {
                return Ok(Some(Piece::Place { number, default: Vec::new() }));
            }
            if self.eat('|') {
                return self.choice((start, number)).map(Some);
            }
            if self.eat('/') {
                self.transform(start)?;
                return Ok(Some(Piece::Place { number, default: Vec::new() }));
            }
            if !self.eat(':') {
                return Err(self.error(start, ErrorKind::Malformed));
            }
            let default = self.closed((start, depth))?;
            return Ok(Some(Piece::Place { number, default }));
        }
        let name = self.name();
        if name.is_empty() {
            return Err(self.error(start, ErrorKind::Malformed));
        }
        if self.eat('}') {
            return Ok(Some(variable_or_end(name)));
        }
        if self.eat('/') {
            self.transform(start)?;
            return Ok(Some(Piece::Variable { name, default: Vec::new() }));
        }
        if !self.eat(':') {
            return Err(self.error(start, ErrorKind::Malformed));
        }
        let default = self.closed((start, depth))?;
        Ok(Some(Piece::Variable { name, default }))
    }

    /// Pieces up to the `}` closing the `${` at `start`.
    fn closed(&mut self, (start, depth): (usize, usize)) -> Result<Vec<Piece>, SyntaxError> {
        let (pieces, closed) = self.pieces((depth + 1, true))?;
        if !closed {
            return Err(self.error(start, ErrorKind::Unclosed));
        }
        Ok(pieces)
    }

    /// `|a,b|}` after `${n`: the options (`\,` `\|` `\\` written as themselves).
    fn choice(&mut self, (start, number): (usize, u32)) -> Result<Piece, SyntaxError> {
        let mut options = vec![String::new()];
        loop {
            let Some(c) = self.bump() else {
                return Err(self.error(start, ErrorKind::Unclosed));
            };
            match c {
                '\\' => match self.peek() {
                    Some(next @ (',' | '|' | '\\')) => {
                        self.at += 1;
                        push_last(&mut options, next);
                    }
                    _ => push_last(&mut options, '\\'),
                },
                ',' => options.push(String::new()),
                '|' if self.eat('}') => {
                    if options.iter().all(String::is_empty) {
                        return Err(self.error(start, ErrorKind::BadChoice));
                    }
                    return Ok(Piece::Choice { number, options });
                }
                '|' => return Err(self.error(start, ErrorKind::BadChoice)),
                c => push_last(&mut options, c),
            }
        }
    }

    /// A transform (`/regex/format/options}` after a name or a number), passed over to its
    /// `}`: what it would change isn't worked out (its value is written as it is).
    fn transform(&mut self, start: usize) -> Result<(), SyntaxError> {
        let mut depth = 0usize;
        loop {
            match self.bump() {
                None => return Err(self.error(start, ErrorKind::Unclosed)),
                Some('\\') => {
                    self.bump();
                }
                Some('{') => depth += 1,
                Some('}') if depth == 0 => return Ok(()),
                Some('}') => depth -= 1,
                Some(_) => {}
            }
        }
    }

    /// A place's number here, if digits come.
    fn number(&mut self, start: usize) -> Result<Option<u32>, SyntaxError> {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        if from == self.at {
            return Ok(None);
        }
        let number = self.text[from..self.at].parse::<u32>().ok().filter(|n| *n <= MAX_NUMBER);
        number.map(Some).ok_or(self.error(start, ErrorKind::BadNumber))
    }

    /// A variable's name here (letters, digits, `_`; not starting with a digit).
    fn name(&mut self) -> String {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            self.at += 1;
        }
        self.text[from..self.at].to_owned()
    }

    /// One more place, choice or variable; refused past [`MAX_PLACES`].
    fn count(&mut self, start: usize) -> Result<(), SyntaxError> {
        self.counted += 1;
        if self.counted > MAX_PLACES {
            return Err(self.error(start, ErrorKind::TooMany));
        }
        Ok(())
    }
}

/// Variable `name`, or the end's place for `CURSOR` (a name for `$0`).
fn variable_or_end(name: String) -> Piece {
    if name == CURSOR {
        return Piece::Place { number: 0, default: Vec::new() };
    }
    Piece::Variable { name, default: Vec::new() }
}

/// The variable that names the end's place (`$CURSOR`: `$0`).
const CURSOR: &str = "CURSOR";

fn push_last(options: &mut [String], c: char) {
    if let Some(last) = options.last_mut() {
        last.push(c);
    }
}
