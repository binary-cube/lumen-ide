//! The syntax of code snippets: a text with places the cursor goes to, one after another.
//!
//! | Written | What it is |
//! |---|---|
//! | `$1`, `${1}` | an empty place; Tab goes through them by number |
//! | `${1:text}` | a place with its text already in (chosen, typed over); may hold others |
//! | `$1` again | the same place elsewhere: written once, shown in every one |
//! | `${1\|a,b\|}` | a choice: its first one written, the others offered |
//! | `$0`, `$CURSOR` | where the cursor stays at the end (none: the end of the text) |
//! | `$NAME`, `${NAME:default}` | a variable, its value given when written out |
//! | `\$`, `\}`, `\\` | the characters themselves |
//! | `${NAME/re/format/}` | a transform: read, passed over (the value written as it is) |
//!
//! [`parse`] reads a body (an interpreter's tree: [`Piece`]s) or says what's wrong and where;
//! [`render`] writes it out with the variables' values and the line's indentation, keeping
//! where each place ended up. Pure: no files, no clock; the values come from the caller.
//! A body may come from anyone's project: its size, depth and places are limited.

mod parse;
mod render;

pub use parse::{Span, parse, spans};
pub use render::{Indent, Rendered, Stop, Variables, render};

/// A body, read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Body {
    pub pieces: Vec<Piece>,
}

/// A part of a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Text as it is (escapes already taken out).
    Text(String),
    /// A place for the cursor: its number, its text (other pieces, perhaps places).
    Place { number: u32, default: Vec<Piece> },
    /// A choice: its number and its options (the first written).
    Choice { number: u32, options: Vec<String> },
    /// A variable: its name and what's written when it has no value.
    Variable { name: String, default: Vec<Piece> },
}

impl Body {
    /// The variables it names, each once, in the order they first come.
    pub fn variables(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        walk(&self.pieces, &mut |piece| {
            if let Piece::Variable { name, .. } = piece
                && !names.contains(&name.as_str())
            {
                names.push(name);
            }
        });
        names
    }

    /// The places' numbers, each once, ascending (`0`, the end, last when it's there).
    pub fn places(&self) -> Vec<u32> {
        let mut numbers: Vec<u32> = Vec::new();
        walk(&self.pieces, &mut |piece| {
            if let Piece::Place { number, .. } | Piece::Choice { number, .. } = piece
                && !numbers.contains(number)
            {
                numbers.push(*number);
            }
        });
        numbers.sort_by_key(|n| (*n == 0, *n));
        numbers
    }
}

/// Every piece of `pieces`, those inside places and defaults too.
fn walk<'a>(pieces: &'a [Piece], f: &mut dyn FnMut(&'a Piece)) {
    for piece in pieces {
        f(piece);
        if let Piece::Place { default, .. } | Piece::Variable { default, .. } = piece {
            walk(default, f);
        }
    }
}

/// What's wrong in a body, and where (a byte of it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyntaxError {
    pub at: usize,
    pub kind: ErrorKind,
}

/// What's wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// A `${` never closed by its `}`.
    Unclosed,
    /// `${…}` that's neither a number nor a name (`${}`, `${-}`).
    Malformed,
    /// A choice without an option, or not ended by `|}`.
    BadChoice,
    /// A place number too large.
    BadNumber,
    /// Places held in places deeper than [`MAX_DEPTH`].
    TooDeep,
    /// More places and variables than [`MAX_PLACES`].
    TooMany,
    /// A body longer than [`MAX_BODY`] bytes.
    TooLong,
}

/// The longest body read (bytes): a template, not a file.
pub const MAX_BODY: usize = 64 * 1024;
/// How deep places may hold places.
pub const MAX_DEPTH: usize = 8;
/// The most places, choices and variables in a body.
pub const MAX_PLACES: usize = 100;
/// The longest text written out (bytes): variables' values (a selection) included.
pub const MAX_RENDERED: usize = 1024 * 1024;

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
