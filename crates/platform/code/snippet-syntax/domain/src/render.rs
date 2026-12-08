//! Writing a body out: its text with the variables' values, each new line indented as the
//! line it goes into, and where each place ended up.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::{Body, MAX_DEPTH, MAX_RENDERED, Piece};

/// The variables' values, given by whoever writes the body out (the editor, a preview).
pub trait Variables {
    /// Variable `name`'s value; `None`: unknown here (its default is written, else nothing).
    fn value(&self, name: &str) -> Option<String>;
}

/// No variables known: every one writes its default.
impl Variables for () {
    fn value(&self, _name: &str) -> Option<String> {
        None
    }
}

/// How the lines after the first are indented: the line's own indentation, and what a tab
/// at a line's start in the body becomes (the file's unit: spaces or a tab).
#[derive(Debug, Clone, Copy, Default)]
pub struct Indent<'a> {
    pub line: &'a str,
    pub unit: &'a str,
}

/// A place, written out: its number, every range it shows in (the first is where the
/// cursor goes; the others follow what's typed there), and its options when it's a choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    pub number: u32,
    pub ranges: Vec<Range<usize>>,
    pub choices: Vec<String>,
}

/// A body written out: its text, its places by number (`$0` left out), and where `$0` is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rendered {
    pub text: String,
    pub stops: Vec<Stop>,
    /// Where the cursor stays at the end (`$0`); `None`: the text's end.
    pub end: Option<usize>,
    /// It would have been longer than [`MAX_RENDERED`] and was cut: not to be put in place of
    /// anything (a selection surrounded would lose its end).
    pub cut: bool,
}

impl Rendered {
    /// Where the cursor goes first: the first place, else `$0`, else the end.
    pub fn first_cursor(&self) -> usize {
        self.stops
            .first()
            .and_then(|s| s.ranges.first())
            .map_or(self.end.unwrap_or(self.text.len()), |r| r.start)
    }
}

/// `body` written out with `variables`' values, indented by `indent`.
pub fn render(body: &Body, variables: &dyn Variables, indent: Indent<'_>) -> Rendered {
    let mut defined: HashMap<u32, &[Piece]> = HashMap::new();
    let mut choices: HashMap<u32, Vec<String>> = HashMap::new();
    collect(&body.pieces, (&mut defined, &mut choices));
    let mut writer = Writer {
        out: Rendered::default(),
        indent,
        line_start: false,
        variables,
        defined,
        choices,
        written: HashSet::new(),
        ranges: HashMap::new(),
    };
    writer.pieces(&body.pieces, 0);
    let mut out = writer.out;
    let mut stops: Vec<Stop> = writer
        .ranges
        .into_iter()
        .filter(|(n, _)| *n != 0)
        .map(|(number, ranges)| Stop {
            number,
            ranges,
            choices: writer.choices.get(&number).cloned().unwrap_or_default(),
        })
        .collect();
    stops.sort_by_key(|s| s.number);
    out.stops = stops;
    out
}

/// Each place's text, by its number.
type Defined<'a> = HashMap<u32, &'a [Piece]>;
/// Each choice's options, by its number.
type Choices = HashMap<u32, Vec<String>>;

/// Each place's text (the first occurrence that has one) and each choice's options.
fn collect<'a>(pieces: &'a [Piece], (defined, choices): (&mut Defined<'a>, &mut Choices)) {
    for piece in pieces {
        match piece {
            Piece::Place { number, default } => {
                if !default.is_empty() {
                    defined.entry(*number).or_insert(default);
                }
                collect(default, (defined, choices));
            }
            Piece::Choice { number, options } => {
                choices.entry(*number).or_insert_with(|| options.clone());
            }
            Piece::Variable { default, .. } => collect(default, (defined, choices)),
            Piece::Text(_) => {}
        }
    }
}

/// The writing under way.
struct Writer<'a> {
    out: Rendered,
    indent: Indent<'a>,
    /// Right after a line break (a tab here is the file's unit).
    line_start: bool,
    variables: &'a dyn Variables,
    defined: HashMap<u32, &'a [Piece]>,
    choices: HashMap<u32, Vec<String>>,
    /// The places whose text is being written (a place inside its own text isn't again).
    written: HashSet<u32>,
    ranges: HashMap<u32, Vec<Range<usize>>>,
}

impl Writer<'_> {
    fn pieces(&mut self, pieces: &[Piece], depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        for piece in pieces {
            match piece {
                Piece::Text(text) => self.push(text),
                Piece::Place { number, .. } => self.place(*number, depth),
                Piece::Choice { number, .. } => self.place(*number, depth),
                Piece::Variable { name, default } => match self.variables.value(name) {
                    Some(value) => self.push(&value),
                    None => self.pieces(default, depth + 1),
                },
            }
        }
    }

    /// Place `number` here: its text (the same in every occurrence), its range kept.
    fn place(&mut self, number: u32, depth: usize) {
        let start = self.out.text.len();
        if number == 0 && self.out.end.is_none() {
            self.out.end = Some(start);
        }
        if self.written.insert(number) {
            if let Some(default) = self.defined.get(&number).copied() {
                self.pieces(default, depth + 1);
            } else if let Some(first) = self.choices.get(&number).and_then(|c| c.first()).cloned() {
                self.push(&first);
            }
            self.written.remove(&number);
        }
        let end = self.out.text.len();
        self.ranges.entry(number).or_default().push(start..end);
    }

    /// `text` written, each line after a break indented, a leading tab made the unit.
    fn push(&mut self, text: &str) {
        for c in text.chars() {
            if self.out.text.len() + c.len_utf8() > MAX_RENDERED {
                self.out.cut = true;
                return;
            }
            match c {
                '\n' => {
                    self.out.text.push('\n');
                    self.out.text.push_str(self.indent.line);
                    self.line_start = true;
                }
                '\t' if self.line_start && !self.indent.unit.is_empty() => {
                    self.out.text.push_str(self.indent.unit);
                }
                c => {
                    self.out.text.push(c);
                    self.line_start = false;
                }
            }
        }
    }
}
