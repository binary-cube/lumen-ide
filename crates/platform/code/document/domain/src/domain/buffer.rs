//! The text buffer: a rope (see ADR-0004), or a large file's pieces (`pieces`), hidden
//! behind one byte-offset API.
//!
//! Internally, lines are separated only by `\n`; the original terminator (LF / CRLF) is
//! kept in [`crate::LineEnding`] and reapplied on save.

use std::ops::Range;
use std::sync::Arc;

use kernel::TextPosition;
use ropey::Rope;

use super::pieces::{PieceChunks, Pieces, SourceError, TextSource};

/// Where the text is: a rope (every file read whole, the small ones), or a large file's
/// pieces over its bytes kept outside (mapped: never held whole). The same answers either way.
#[derive(Debug, Clone)]
enum Store {
    Rope(Rope),
    Pieces(Pieces),
}

impl Default for Store {
    fn default() -> Self {
        Self::Rope(Rope::new())
    }
}

/// The chunks of a range, from either store.
#[derive(Debug, Clone)]
pub enum Chunks<'a> {
    Rope(ropey::iter::Chunks<'a>),
    Pieces(PieceChunks<'a>),
}

impl<'a> Iterator for Chunks<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        match self {
            Self::Rope(chunks) => chunks.next(),
            Self::Pieces(chunks) => chunks.next(),
        }
    }
}

impl Store {
    fn len(&self) -> usize {
        match self {
            Self::Rope(rope) => rope.len_bytes(),
            Self::Pieces(text) => text.len(),
        }
    }

    fn line_count(&self) -> usize {
        match self {
            Self::Rope(rope) => rope.len_lines(),
            Self::Pieces(text) => text.line_count(),
        }
    }

    fn line_of(&self, offset: usize) -> usize {
        match self {
            Self::Rope(rope) => rope.byte_to_line(offset.min(rope.len_bytes())),
            Self::Pieces(text) => text.line_of(offset),
        }
    }

    fn line_start(&self, line: usize) -> usize {
        match self {
            Self::Rope(rope) => rope.line_to_byte(line.min(rope.len_lines())),
            Self::Pieces(text) => text.line_start(line),
        }
    }

    fn line_len(&self, line: usize) -> usize {
        match self {
            Self::Rope(rope) => {
                if line >= rope.len_lines() {
                    return 0;
                }
                let slice = rope.line(line);
                let len = slice.len_bytes();
                if len > 0 && slice.byte(len - 1) == b'\n' { len - 1 } else { len }
            }
            Self::Pieces(text) => text.line_len(line),
        }
    }

    fn write_line(&self, line: usize, out: &mut String) {
        match self {
            Self::Rope(rope) => write_line(rope, line, out),
            Self::Pieces(text) => text.write_line(line, out),
        }
    }

    /// The nearest char boundary at or before `offset` (O(log n), no copy).
    fn floor_char_boundary(&self, offset: usize) -> usize {
        match self {
            Self::Rope(rope) => {
                let offset = offset.min(rope.len_bytes());
                rope.char_to_byte(rope.byte_to_char(offset))
            }
            Self::Pieces(text) => text.floor_char_boundary(offset),
        }
    }

    /// The chunks of `range`, its ends moved back to a character's start.
    fn chunks_in(&self, range: Range<usize>) -> Chunks<'_> {
        let len = self.len();
        let end = self.floor_char_boundary(range.end.min(len));
        let start = self.floor_char_boundary(range.start.min(len)).min(end);
        match self {
            Self::Rope(rope) => Chunks::Rope(rope.byte_slice(start..end).chunks()),
            Self::Pieces(text) => Chunks::Pieces(text.chunks_in(start..end)),
        }
    }

    fn chunk_from(&self, offset: usize) -> &[u8] {
        match self {
            Self::Rope(rope) => {
                if offset >= rope.len_bytes() {
                    return &[];
                }
                let (chunk, chunk_start, _, _) = rope.chunk_at_byte(offset);
                &chunk.as_bytes()[offset - chunk_start..]
            }
            Self::Pieces(text) => text.chunk_from(offset),
        }
    }

    fn position(&self, offset: usize) -> TextPosition {
        let offset = offset.min(self.len());
        let line = self.line_of(offset);
        TextPosition::new(line as u32, (offset - self.line_start(line)) as u32)
    }
}

/// The text of a document: a rope (see ADR-0004), or a large file's pieces, behind one
/// byte-offset API.
#[derive(Debug, Clone, Default)]
pub struct TextBuffer {
    store: Store,
}

/// An immutable, cheap (O(1)) copy of the text, for work on other threads.
#[derive(Debug, Clone)]
pub struct TextSnapshot {
    store: Store,
}

impl TextSnapshot {
    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.len() == 0
    }

    pub fn line_count(&self) -> usize {
        self.store.line_count()
    }

    pub fn write_line(&self, line: usize, out: &mut String) {
        self.store.write_line(line, out);
    }

    /// The bytes from `offset` to the end of the chunk that contains it. Empty past
    /// the end of the text. For parsers that read incrementally (bytes: an offset inside
    /// a multi-byte character is answered, not a panic).
    pub fn chunk_from(&self, offset: usize) -> &[u8] {
        self.store.chunk_from(offset)
    }

    /// The text chunks covering the range (without copying).
    pub fn chunks_in(&self, range: std::ops::Range<usize>) -> Chunks<'_> {
        // The ends are aligned to a character boundary (an offset in the middle of a
        // UTF-8 character, e.g. `start + 256` over a diacritic, must not break anything).
        self.store.chunks_in(range)
    }

    pub fn slice(&self, range: std::ops::Range<usize>) -> String {
        self.chunks_in(range).collect()
    }

    pub fn line_of(&self, offset: usize) -> usize {
        self.store.line_of(offset)
    }

    pub fn line_start(&self, line: usize) -> usize {
        self.store.line_start(line)
    }

    pub fn position(&self, offset: usize) -> TextPosition {
        self.store.position(offset)
    }
}

impl TextBuffer {
    pub fn new(text: &str) -> Self {
        Self { store: Store::Rope(Rope::from_str(text)) }
    }

    /// A large file's text over its bytes kept outside (`source`: mapped), never copied
    /// whole: its lines counted once (one pass), the edits laid over it. `Err`: not UTF-8.
    pub fn over(source: Arc<dyn TextSource>) -> Result<Self, SourceError> {
        Ok(Self { store: Store::Pieces(Pieces::new(source)?) })
    }

    /// The text that may hold what its file's couldn't: all of it, or for a text over a file
    /// (see [`Self::over`]) only what edits added.
    pub fn typed(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        match &self.store {
            Store::Rope(_) => Box::new(self.chunks()),
            Store::Pieces(text) => Box::new(text.added()),
        }
    }

    /// `source` taken as this text grown (a large file written on since: a log), only its new
    /// bytes counted. `None`: this isn't its file's text unchanged, or `source` doesn't
    /// start with it (index it whole: [`Self::over`]).
    pub fn grown(&self, source: Arc<dyn TextSource>) -> Option<Result<Self, SourceError>> {
        let Store::Pieces(text) = &self.store else { return None };
        Some(text.grown(source)?.map(|text| Self { store: Store::Pieces(text) }))
    }

    /// The text is a large file's, kept outside (see [`Self::over`]).
    pub fn is_outside(&self) -> bool {
        matches!(self.store, Store::Pieces(_))
    }

    /// The length in UTF-8 bytes.
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// The bytes it holds in memory: its length for a rope, its index and edits for a large
    /// file's text (the file itself stays where it is).
    pub fn held(&self) -> usize {
        match &self.store {
            Store::Rope(rope) => rope.len_bytes(),
            Store::Pieces(text) => text.held(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.store.len() == 0
    }

    /// The number of lines; a text ending with `\n` has an empty last line.
    pub fn line_count(&self) -> usize {
        self.store.line_count()
    }

    /// The line containing the offset (clamped at the end).
    pub fn line_of(&self, offset: usize) -> usize {
        self.store.line_of(offset)
    }

    pub fn line_start(&self, line: usize) -> usize {
        self.store.line_start(line)
    }

    /// The end of the line, without `\n`.
    /// The offset `chars` characters after `from`, at most `limit` (a far column of a long
    /// line found from the characters' counts: nothing copied).
    pub fn char_offset(&self, from: usize, (chars, limit): (usize, usize)) -> usize {
        let limit = self.floor_char_boundary(limit.min(self.len()));
        let from = self.floor_char_boundary(from.min(limit));
        // The last byte whose character start has at most `chars` characters before it, from
        // `from`: a binary search over bytes (the count only grows with them).
        let (mut low, mut high) = (from, limit);
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            if self.char_count(from..self.floor_char_boundary(mid)) <= chars {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        self.floor_char_boundary(low)
    }

    /// Line `line` (without its `\n`) into `out`, at most `max` bytes of it (cut on a
    /// character's start): a line of hundreds of megabytes (a minified file's) is never
    /// copied whole to be shown. `true`: cut.
    pub fn write_line_upto(&self, line: usize, max: usize, out: &mut String) -> bool {
        out.clear();
        let (start, end) = (self.line_start(line), self.line_end(line));
        let cut = end - start > max;
        let to = if cut { self.floor_char_boundary(start + max) } else { end };
        for chunk in self.store.chunks_in(start..to) {
            out.push_str(chunk);
        }
        cut
    }

    /// The text in `range` into `out` (its ends moved back to a character's start): a part
    /// of a long line read without copying the rest.
    pub fn write_slice(&self, range: Range<usize>, out: &mut String) {
        out.clear();
        let range = self.clamp(range);
        let (from, to) =
            (self.floor_char_boundary(range.start), self.floor_char_boundary(range.end));
        for chunk in self.store.chunks_in(from..to.max(from)) {
            out.push_str(chunk);
        }
    }

    pub fn line_end(&self, line: usize) -> usize {
        let start = self.line_start(line);
        start + self.line_len(line)
    }

    /// The line's length in bytes, without `\n`.
    pub fn line_len(&self, line: usize) -> usize {
        self.store.line_len(line)
    }

    /// Writes the line's content (without `\n`) into `out`, reusing its memory.
    pub fn write_line(&self, line: usize, out: &mut String) {
        self.store.write_line(line, out);
    }

    pub fn line_text(&self, line: usize) -> String {
        let mut s = String::new();
        self.write_line(line, &mut s);
        s
    }

    /// The text in `range`, its ends clamped and moved back to a char's start (a range kept
    /// from an older version may fall inside one now: never a panic).
    pub fn slice(&self, range: Range<usize>) -> String {
        let range = self.clamp(range);
        match &self.store {
            Store::Rope(rope) => {
                let (start, end) =
                    (self.floor_char_boundary(range.start), self.floor_char_boundary(range.end));
                rope.byte_slice(start..end.max(start)).to_string()
            }
            Store::Pieces(_) => self.store.chunks_in(range).collect(),
        }
    }

    /// The nearest char boundary at or before `offset` (O(log n), no copy).
    pub fn floor_char_boundary(&self, offset: usize) -> usize {
        self.store.floor_char_boundary(offset)
    }

    /// How many characters the range has (O(log n) either way, without copying).
    pub fn char_count(&self, range: Range<usize>) -> usize {
        let range = self.clamp(range);
        match &self.store {
            Store::Rope(rope) => rope.byte_to_char(range.end) - rope.byte_to_char(range.start),
            Store::Pieces(text) => text.char_count(range),
        }
    }

    pub fn char_before(&self, offset: usize) -> Option<char> {
        match &self.store {
            Store::Rope(rope) => {
                let idx = rope.byte_to_char(offset.min(rope.len_bytes()));
                (idx > 0).then(|| rope.char(idx - 1))
            }
            Store::Pieces(text) => text.char_before(offset),
        }
    }

    pub fn char_after(&self, offset: usize) -> Option<char> {
        match &self.store {
            Store::Rope(rope) => {
                let idx = rope.byte_to_char(offset.min(rope.len_bytes()));
                (idx < rope.len_chars()).then(|| rope.char(idx))
            }
            Store::Pieces(text) => text.char_after(offset),
        }
    }

    pub fn position(&self, offset: usize) -> TextPosition {
        self.store.position(offset)
    }

    pub fn offset(&self, pos: TextPosition) -> usize {
        let line = (pos.line.0 as usize).min(self.line_count().saturating_sub(1));
        self.line_start(line) + (pos.column.0 as usize).min(self.line_len(line))
    }

    /// Replaces the byte range with `text`. The ends must be character boundaries.
    pub fn replace(&mut self, range: Range<usize>, text: &str) {
        let range = self.clamp(range);
        match &mut self.store {
            Store::Rope(rope) => {
                let start = rope.byte_to_char(range.start);
                let end = rope.byte_to_char(range.end);
                if start < end {
                    rope.remove(start..end);
                }
                if !text.is_empty() {
                    rope.insert(start, text);
                }
            }
            Store::Pieces(pieces) => pieces.replace(range, text),
        }
    }

    pub fn snapshot(&self) -> TextSnapshot {
        TextSnapshot { store: self.store.clone() }
    }

    pub fn chunks(&self) -> Chunks<'_> {
        self.store.chunks_in(0..self.len())
    }

    /// The first `needle` at or after `from` (as `text[from..].find`), searched over the
    /// chunks: nothing copied but a needle's length around each chunk's end.
    pub fn find(&self, needle: &str, from: usize) -> Option<usize> {
        self.search(needle, from, 1).first().copied()
    }

    /// Every `needle`, apart (as `text.match_indices`), over the chunks.
    pub fn find_all(&self, needle: &str) -> Vec<usize> {
        self.search(needle, 0, usize::MAX)
    }

    fn search(&self, needle: &str, from: usize, limit: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let len = self.len();
        if needle.is_empty() || limit == 0 || from > len {
            return out;
        }
        let from = self.floor_char_boundary(from);
        // The chunk being searched, after the end of the ones before that may start a match.
        let mut window = String::new();
        let mut window_start = from;
        // Where the next match may start (after the last one: they don't overlap).
        let mut next = from;
        let keep = needle.len() - 1;
        for chunk in self.store.chunks_in(from..len) {
            window.push_str(chunk);
            let at = next - window_start;
            for (i, _) in window[at..].match_indices(needle) {
                let start = window_start + at + i;
                out.push(start);
                if out.len() >= limit {
                    return out;
                }
                next = start + needle.len();
            }
            if window.len() > keep {
                let mut cut = window.len() - keep;
                while !window.is_char_boundary(cut) {
                    cut -= 1;
                }
                window.drain(..cut);
                window_start += cut;
                next = next.max(window_start);
            }
        }
        out
    }

    /// The whole text, copied into a string of exactly its size (`to_string` goes through
    /// `Display`, growing the string by doubling: about twice the bytes allocated and copied).
    pub fn text(&self) -> String {
        let mut text = String::with_capacity(self.len());
        for chunk in self.chunks() {
            text.push_str(chunk);
        }
        text
    }

    fn clamp(&self, range: Range<usize>) -> Range<usize> {
        let len = self.len();
        range.start.min(len)..range.end.clamp(range.start.min(len), len)
    }
}

impl std::fmt::Display for TextBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for chunk in self.chunks() {
            f.write_str(chunk)?;
        }
        Ok(())
    }
}

fn write_line(rope: &Rope, line: usize, out: &mut String) {
    out.clear();
    if line >= rope.len_lines() {
        return;
    }
    for chunk in rope.line(line).chunks() {
        out.push_str(chunk);
    }
    if out.ends_with('\n') {
        out.pop();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/domain/buffer.rs"]
mod tests;
