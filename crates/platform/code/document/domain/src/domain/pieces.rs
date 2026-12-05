//! A large file's text, never held whole: its bytes stay where the infrastructure keeps them
//! (a file mapped into memory, a [`TextSource`]), read only where they're asked for; edits are
//! laid over them as pieces (a piece table: spans of the original and of what was typed).
//!
//! What's kept is small: a count of the lines before every [`BLOCK`] bytes of the original
//! (made once, in one pass), the pieces and their sums. A line's start is found from the
//! count before its block, then by counting inside the block — a few microseconds, at any size.
//!
//! Lines are separated by `\n` only (as the buffer's doc says); the text is UTF-8, checked
//! when the source is taken. A source changed under it (another program truncating a mapped
//! file) is read as far as it's still valid text, never a panic.

use std::ops::Range;
use std::sync::Arc;

/// Bytes the document reads and never writes: a large file mapped by the infrastructure (a
/// port: the domain never opens a file).
pub trait TextSource: Send + Sync + std::fmt::Debug {
    fn bytes(&self) -> &[u8];
}

/// The bytes counted at a time by the line index: a line's start is found by counting at most
/// this many bytes (under a µs), the index costs 8 bytes per block (4 MB for 2 GB).
const BLOCK: usize = 4 * 1024;

/// The most bytes one chunk of the original gives at a time: whoever walks the chunks (a
/// search keeping a needle's length between them, an encoder) never holds the file whole.
const CHUNK: usize = 64 * 1024;

/// The bytes a line is first read in (most lines are shorter), doubled while it goes on.
const LINE_WINDOW: usize = 256;

/// A piece added by an edit grows in place (typing) up to this many bytes, then a new one
/// starts: a key copies at most this much.
const GROW: usize = 4 * 1024;

/// Why a source can't be a document's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SourceError {
    /// Its bytes aren't UTF-8 (another encoding: read whole, as a small file is).
    #[error("not UTF-8 text")]
    NotUtf8,
}

/// The original text and where its lines are.
#[derive(Debug)]
struct Original {
    source: Arc<dyn TextSource>,
    /// The `\n` before each block (`lines_before[k]`: in `bytes[..k * BLOCK]`).
    lines_before: Vec<usize>,
    /// The characters before each block (a selection's count is a difference, as a rope's).
    chars_before: Vec<usize>,
}

impl Original {
    fn new(source: Arc<dyn TextSource>) -> Result<Self, SourceError> {
        let bytes = source.bytes();
        if std::str::from_utf8(bytes).is_err() {
            return Err(SourceError::NotUtf8);
        }
        let blocks = bytes.len() / BLOCK + 1;
        let (mut lines_before, mut chars_before) =
            (Vec::with_capacity(blocks), Vec::with_capacity(blocks));
        let (mut lines, mut chars) = (0, 0);
        for block in bytes.chunks(BLOCK) {
            lines_before.push(lines);
            chars_before.push(chars);
            lines += newlines(block);
            chars += char_starts(block);
        }
        Ok(Self { source, lines_before, chars_before })
    }

    /// `source`, which holds this text and more after it (a file grown since: a log written
    /// on), indexed from where this one's index ends: only what's new is counted. `None`:
    /// shorter, or its first or last block differs (not the same text grown: index it anew).
    fn grown(&self, source: Arc<dyn TextSource>) -> Option<Result<Self, SourceError>> {
        let (old, new) = (self.bytes(), source.bytes());
        let last = self.lines_before.len().saturating_sub(1) * BLOCK;
        let first = BLOCK.min(old.len());
        if new.len() < old.len()
            || new.get(last..old.len()) != old.get(last..)
            || new.get(..first) != old.get(..first)
        {
            return None;
        }
        // Only what's new is checked: the old text was, and it ends on a character's end (a
        // block's start may fall inside a character).
        if std::str::from_utf8(&new[old.len()..]).is_err() {
            return Some(Err(SourceError::NotUtf8));
        }
        let mut lines_before = self.lines_before.clone();
        let mut chars_before = self.chars_before.clone();
        let (mut lines, mut chars) =
            (lines_before.pop().unwrap_or(0), chars_before.pop().unwrap_or(0));
        for block in new[last..].chunks(BLOCK) {
            lines_before.push(lines);
            chars_before.push(chars);
            lines += newlines(block);
            chars += char_starts(block);
        }
        if lines_before.is_empty() {
            lines_before.push(0);
            chars_before.push(0);
        }
        Some(Ok(Self { source, lines_before, chars_before }))
    }

    /// The characters in `bytes[..offset]` (`offset` on a character's start).
    fn chars_to(&self, offset: usize) -> usize {
        let bytes = self.bytes();
        let offset = offset.min(bytes.len());
        let block = (offset / BLOCK).min(self.chars_before.len().saturating_sub(1));
        let before = self.chars_before.get(block).copied().unwrap_or(0);
        before + char_starts(&bytes[(block * BLOCK).min(offset)..offset])
    }

    fn bytes(&self) -> &[u8] {
        self.source.bytes()
    }

    /// The text in `range` (already on character boundaries): as far as it's still text if the
    /// source changed under it, empty past its end.
    fn text(&self, range: Range<usize>) -> &str {
        let bytes = self.bytes();
        let end = range.end.min(bytes.len());
        bytes.get(range.start.min(end)..end).map_or("", valid_prefix)
    }

    /// The `\n` in `bytes[..offset]`.
    fn line_of(&self, offset: usize) -> usize {
        let bytes = self.bytes();
        let offset = offset.min(bytes.len());
        let block = offset / BLOCK;
        let before = self.lines_before.get(block).copied().unwrap_or_else(|| {
            // Past the index (the source grew): counted from the last block.
            self.lines_before.last().copied().unwrap_or(0)
        });
        let from = block.min(self.lines_before.len().saturating_sub(1)) * BLOCK;
        before + newlines(&bytes[from.min(offset)..offset])
    }

    /// Where the text after the `line`-th `\n` (counted from the start, `line` ≥ 1) begins;
    /// `None`: there aren't that many.
    fn after_newline(&self, line: usize) -> Option<usize> {
        let bytes = self.bytes();
        // The last block with fewer `\n` before it than `line`: the one it's in.
        let block = self.lines_before.partition_point(|&n| n < line).checked_sub(1)?;
        let from = block * BLOCK;
        let wanted = line - self.lines_before[block];
        nth_newline(bytes.get(from..)?, wanted).map(|at| from + at + 1)
    }

    /// Whether `offset` starts a character (or is the end).
    fn is_boundary(&self, offset: usize) -> bool {
        self.bytes().get(offset).is_none_or(|&b| !is_continuation(b))
    }
}

/// What a piece is made of.
#[derive(Debug, Clone)]
enum Part {
    /// A span of the original.
    Original(Range<usize>),
    /// Text an edit added: `text[range]`.
    Added(Arc<str>, Range<usize>),
}

#[derive(Debug, Clone)]
struct Piece {
    part: Part,
    /// Its `\n`.
    newlines: usize,
}

impl Piece {
    fn len(&self) -> usize {
        match &self.part {
            Part::Original(r) | Part::Added(_, r) => r.len(),
        }
    }
}

/// A large text: the original's pieces and the edits' (see the module's doc). Cloned in O(1)
/// (a snapshot for a worker); an edit copies the list of pieces, never the text.
#[derive(Debug, Clone)]
pub(crate) struct Pieces {
    original: Arc<Original>,
    pieces: Arc<Vec<Piece>>,
    /// The bytes and the `\n` before each piece.
    before: Arc<Vec<(usize, usize)>>,
    len: usize,
    newlines: usize,
}

impl Pieces {
    /// `source`'s text, its lines counted (one pass over it).
    pub(crate) fn new(source: Arc<dyn TextSource>) -> Result<Self, SourceError> {
        Ok(Self::from_original(Arc::new(Original::new(source)?)))
    }

    /// The text of `original`, whole, in one piece.
    fn from_original(original: Arc<Original>) -> Self {
        let len = original.bytes().len();
        let newlines = original.lines_before.last().copied().unwrap_or(0)
            + newlines(
                &original.bytes()[(original.lines_before.len().saturating_sub(1)) * BLOCK..],
            );
        let pieces = if len == 0 {
            Vec::new()
        } else {
            vec![Piece { part: Part::Original(0..len), newlines }]
        };
        let mut text = Self {
            original,
            pieces: Arc::new(pieces),
            before: Arc::new(Vec::new()),
            len,
            newlines,
        };
        text.sum();
        text
    }

    /// `source` as this text grown (see `Original::grown`), only its new bytes counted, if
    /// this text is its file's unchanged (no edits laid over it). `None`: not so.
    pub(crate) fn grown(&self, source: Arc<dyn TextSource>) -> Option<Result<Self, SourceError>> {
        let whole = self.original.bytes().len();
        let unedited = match self.pieces.as_slice() {
            [] => whole == 0,
            [piece] => matches!(&piece.part, Part::Original(r) if *r == (0..whole)),
            _ => false,
        };
        if !unedited {
            return None;
        }
        let original = match self.original.grown(source)? {
            Ok(original) => Arc::new(original),
            Err(e) => return Some(Err(e)),
        };
        Some(Ok(Self::from_original(original)))
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// The text edits added, piece by piece.
    pub(crate) fn added(&self) -> impl Iterator<Item = &str> {
        self.pieces.iter().filter_map(|p| match &p.part {
            Part::Added(text, range) => text.get(range.clone()),
            Part::Original(_) => None,
        })
    }

    /// The bytes it holds in memory: the index, the pieces and the edits' text (the original
    /// stays where it is).
    pub(crate) fn held(&self) -> usize {
        let index = self.original.lines_before.len() * 2 * std::mem::size_of::<usize>();
        let pieces = self.pieces.len() * (std::mem::size_of::<Piece>() + 16);
        let added: usize = self
            .pieces
            .iter()
            .map(|p| match &p.part {
                Part::Added(text, _) => text.len(),
                Part::Original(_) => 0,
            })
            .sum();
        index + pieces + added
    }

    /// The lines: one more than the `\n`.
    pub(crate) fn line_count(&self) -> usize {
        self.newlines + 1
    }

    /// The piece holding byte `offset` (the last one for the end) and where it starts.
    fn piece_at(&self, offset: usize) -> Option<(usize, usize)> {
        let i = self.before.partition_point(|&(start, _)| start <= offset).checked_sub(1)?;
        Some((i, self.before[i].0))
    }

    fn piece_text<'a>(&'a self, piece: &'a Piece, within: Range<usize>) -> &'a str {
        match &piece.part {
            Part::Original(r) => self.original.text(r.start + within.start..r.start + within.end),
            Part::Added(text, r) => text
                .as_bytes()
                .get(r.start + within.start..r.start + within.end)
                .map_or("", valid_prefix),
        }
    }

    /// The `\n` in the piece's first `upto` bytes.
    fn piece_newlines(&self, piece: &Piece, upto: usize) -> usize {
        match &piece.part {
            Part::Original(r) => {
                self.original.line_of(r.start + upto) - self.original.line_of(r.start)
            }
            Part::Added(text, r) => newlines(&text.as_bytes()[r.start..r.start + upto]),
        }
    }

    /// The line holding `offset` (clamped to the end).
    pub(crate) fn line_of(&self, offset: usize) -> usize {
        let offset = offset.min(self.len);
        let Some((i, start)) = self.piece_at(offset) else { return 0 };
        let piece = &self.pieces[i];
        self.before[i].1 + self.piece_newlines(piece, (offset - start).min(piece.len()))
    }

    /// Where `line` starts (the end past the last).
    pub(crate) fn line_start(&self, line: usize) -> usize {
        if line == 0 {
            return 0;
        }
        if line > self.newlines {
            return self.len;
        }
        // The piece holding the `line`-th `\n`: the last with fewer before it.
        let Some(i) = self.before.partition_point(|&(_, n)| n < line).checked_sub(1) else {
            return 0;
        };
        let (start, before) = self.before[i];
        let wanted = line - before;
        let local = match &self.pieces[i].part {
            Part::Original(r) => {
                let first = self.original.line_of(r.start);
                self.original.after_newline(first + wanted).map(|at| at - r.start)
            }
            Part::Added(text, r) => {
                nth_newline(&text.as_bytes()[r.clone()], wanted).map(|at| at + 1)
            }
        };
        local.map_or(self.len, |at| start + at)
    }

    /// The line's length without its `\n`, from where it and the next line start (the index:
    /// never walked).
    pub(crate) fn line_len(&self, line: usize) -> usize {
        let start = self.line_start(line);
        if line < self.newlines {
            // Up to the next line's `\n`.
            self.line_start(line + 1).saturating_sub(start + 1)
        } else {
            self.len - start
        }
    }

    /// The line's text (without its `\n`) into `out`, found once and copied in one walk.
    pub(crate) fn write_line(&self, line: usize, out: &mut String) {
        out.clear();
        self.walk_line(line, |part| out.push_str(part));
    }

    /// The line's parts given to `each`, from its start to its `\n`; its length.
    fn walk_line(&self, line: usize, mut each: impl FnMut(&str)) -> usize {
        if line > self.newlines {
            return 0;
        }
        let start = self.line_start(line);
        let mut len = 0;
        // Read in windows growing from a line's usual length: a chunk is checked as text
        // whole, never kilobytes past a short line's end.
        let mut window = LINE_WINDOW;
        while start + len < self.len {
            let to = self.floor_char_boundary((start + len + window).min(self.len));
            let to = if to <= start + len { (start + len + 4).min(self.len) } else { to };
            for chunk in self.chunks_in(start + len..to) {
                match chunk.bytes().position(|b| b == b'\n') {
                    Some(at) => {
                        each(&chunk[..at]);
                        return len + at;
                    }
                    None => {
                        each(chunk);
                        len += chunk.len();
                    }
                }
            }
            window = (window * 2).min(CHUNK);
        }
        len
    }

    /// The chunks of `range` (on character boundaries), none longer than [`CHUNK`].
    pub(crate) fn chunks_in(&self, range: Range<usize>) -> PieceChunks<'_> {
        let end = range.end.min(self.len);
        let start = range.start.min(end);
        let piece = self.piece_at(start).map_or(self.pieces.len(), |(i, _)| i);
        PieceChunks { text: self, piece, at: start, end }
    }

    /// The characters in `range` (on character boundaries): from the index for the
    /// original's spans, counted for the edits'.
    pub(crate) fn char_count(&self, range: Range<usize>) -> usize {
        let end = range.end.min(self.len);
        let start = range.start.min(end);
        let Some((first, _)) = self.piece_at(start) else { return 0 };
        let mut count = 0;
        for (piece, &(from, _)) in self.pieces.iter().zip(self.before.iter()).skip(first) {
            if from >= end {
                break;
            }
            let (a, b) = (start.max(from) - from, end.min(from + piece.len()) - from);
            count += match &piece.part {
                Part::Original(r) => {
                    self.original.chars_to(r.start + b) - self.original.chars_to(r.start + a)
                }
                Part::Added(text, r) => char_starts(&text.as_bytes()[r.start + a..r.start + b]),
            };
        }
        count
    }

    /// The byte at `offset` (`None` at the end).
    fn byte(&self, offset: usize) -> Option<u8> {
        if offset >= self.len {
            return None;
        }
        let (i, start) = self.piece_at(offset)?;
        let local = offset - start;
        match &self.pieces[i].part {
            Part::Original(r) => self.original.bytes().get(r.start + local).copied(),
            Part::Added(text, r) => text.as_bytes().get(r.start + local).copied(),
        }
    }

    /// The nearest character start at or before `offset`.
    pub(crate) fn floor_char_boundary(&self, offset: usize) -> usize {
        let mut at = offset.min(self.len);
        // A character is at most 4 bytes: at most 3 steps back.
        for _ in 0..3 {
            match self.byte(at) {
                Some(b) if is_continuation(b) && at > 0 => at -= 1,
                _ => break,
            }
        }
        at
    }

    pub(crate) fn char_after(&self, offset: usize) -> Option<char> {
        let at = self.floor_char_boundary(offset);
        let end = (at + 4).min(self.len);
        self.chunks_in(at..end).flat_map(str::chars).next()
    }

    pub(crate) fn char_before(&self, offset: usize) -> Option<char> {
        let end = self.floor_char_boundary(offset);
        let start = self.floor_char_boundary(end.checked_sub(1)?);
        self.chunks_in(start..end).flat_map(str::chars).next()
    }

    /// The bytes from `offset` to the end of the chunk holding it (a parser reading
    /// incrementally); empty past the end.
    pub(crate) fn chunk_from(&self, offset: usize) -> &[u8] {
        let Some((i, start)) = self.piece_at(offset).filter(|_| offset < self.len) else {
            return &[];
        };
        let piece = &self.pieces[i];
        let local = offset - start;
        match &piece.part {
            Part::Original(r) => {
                let from = r.start + local;
                let to = r.end.min((from / CHUNK + 1) * CHUNK).min(self.original.bytes().len());
                self.original.bytes().get(from..to).unwrap_or_default()
            }
            Part::Added(text, r) => text.as_bytes().get(r.start + local..r.end).unwrap_or_default(),
        }
    }

    /// `range` (on character boundaries) replaced with `text`.
    pub(crate) fn replace(&mut self, range: Range<usize>, text: &str) {
        let end = range.end.min(self.len);
        let start = range.start.min(end);
        if start == end && text.is_empty() {
            return;
        }
        // Typing at the end of the piece last added: it grows (up to `GROW`).
        if start == end && self.grow(start, text) {
            return;
        }
        let pieces = Arc::make_mut(&mut self.pieces);
        let mut kept = Vec::with_capacity(pieces.len() + 2);
        let mut at = 0;
        let mut placed = text.is_empty();
        for piece in pieces.drain(..) {
            let (from, to) = (at, at + piece.len());
            at = to;
            if to <= start || from >= end {
                if from >= end && !placed {
                    kept.push(added(text));
                    placed = true;
                }
                // An insertion at a piece's end: after it.
                kept.push(piece);
                continue;
            }
            // The piece's part before the range, then the new text, then its part after.
            if from < start {
                kept.push(self_cut(&self.original, &piece, 0..start - from));
            }
            if !placed {
                kept.push(added(text));
                placed = true;
            }
            if to > end {
                kept.push(self_cut(&self.original, &piece, end - from..to - from));
            }
        }
        if !placed {
            kept.push(added(text));
        }
        *pieces = kept;
        self.sum();
    }

    /// `text` typed at `offset`, the end of the piece last added, while it's small: that
    /// piece made anew with it (one copy of at most [`GROW`] bytes). `false`: not such a
    /// place.
    fn grow(&mut self, offset: usize, text: &str) -> bool {
        let Some((i, start)) = offset.checked_sub(1).and_then(|o| self.piece_at(o)) else {
            return false;
        };
        let piece = &self.pieces[i];
        let Part::Added(old, r) = &piece.part else { return false };
        if start + piece.len() != offset || r.len() + text.len() > GROW {
            return false;
        }
        let joined: Arc<str> = Arc::from(format!("{}{text}", &old[r.clone()]));
        let grown = Piece {
            newlines: newlines(joined.as_bytes()),
            part: Part::Added(Arc::clone(&joined), 0..joined.len()),
        };
        Arc::make_mut(&mut self.pieces)[i] = grown;
        self.sum();
        true
    }

    /// The sums before each piece, the length and the lines, after the pieces changed.
    fn sum(&mut self) {
        let mut before = Vec::with_capacity(self.pieces.len());
        let (mut len, mut lines) = (0, 0);
        for piece in self.pieces.iter() {
            before.push((len, lines));
            len += piece.len();
            lines += piece.newlines;
        }
        self.before = Arc::new(before);
        self.len = len;
        self.newlines = lines;
    }
}

/// A new piece of `text`.
fn added(text: &str) -> Piece {
    Piece { newlines: newlines(text.as_bytes()), part: Part::Added(Arc::from(text), 0..text.len()) }
}

/// `piece`'s bytes `within`, as a piece of their own.
fn self_cut(original: &Original, piece: &Piece, within: Range<usize>) -> Piece {
    match &piece.part {
        Part::Original(r) => {
            let span = r.start + within.start..r.start + within.end;
            let newlines = original.line_of(span.end) - original.line_of(span.start);
            Piece { part: Part::Original(span), newlines }
        }
        Part::Added(text, r) => {
            let span = r.start + within.start..r.start + within.end;
            Piece {
                newlines: newlines(&text.as_bytes()[span.clone()]),
                part: Part::Added(Arc::clone(text), span),
            }
        }
    }
}

/// The chunks of a range of [`Pieces`], each at most [`CHUNK`] bytes, cut on character
/// boundaries.
#[derive(Debug, Clone)]
pub struct PieceChunks<'a> {
    text: &'a Pieces,
    piece: usize,
    at: usize,
    end: usize,
}

impl<'a> Iterator for PieceChunks<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        while self.at < self.end {
            let piece = self.text.pieces.get(self.piece)?;
            let (start, _) = self.text.before[self.piece];
            let piece_end = start + piece.len();
            if self.at >= piece_end {
                self.piece += 1;
                continue;
            }
            let mut to = piece_end.min(self.end).min(self.at + CHUNK);
            if let Part::Original(r) = &piece.part {
                // Cut where a character starts (a chunk never ends inside one).
                while to < piece_end.min(self.end)
                    && !self.text.original.is_boundary(r.start + to - start)
                {
                    to -= 1;
                }
            }
            let chunk = self.text.piece_text(piece, self.at - start..to - start);
            self.at = to;
            if !chunk.is_empty() {
                return Some(chunk);
            }
        }
        None
    }
}

/// The `\n` in `bytes` (counted a block at a time: vectorized).
fn newlines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| b == b'\n').count()
}

/// The bytes counted at once while looking for a `\n` (vectorized), before walking the last
/// of them byte by byte.
const SKIP: usize = 512;

/// Where the `n`-th `\n` of `bytes` is (`n` ≥ 1).
fn nth_newline(bytes: &[u8], n: usize) -> Option<usize> {
    let mut left = n;
    let mut from = 0;
    // Whole runs skipped by counting (vectorized), the last one walked.
    for block in bytes.chunks(SKIP) {
        let here = newlines(block);
        if here < left {
            left -= here;
            from += block.len();
            continue;
        }
        return block
            .iter()
            .enumerate()
            .filter(|(_, b)| **b == b'\n')
            .nth(left - 1)
            .map(|(i, _)| from + i);
    }
    None
}

/// `bytes` as text, as far as they are text (a range ending inside a character: up to it).
fn valid_prefix(bytes: &[u8]) -> &str {
    match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or_default(),
    }
}

/// The characters starting in `bytes` (every byte but the continuations: vectorized).
fn char_starts(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| !is_continuation(b)).count()
}

/// A UTF-8 continuation byte (`10xxxxxx`): never a character's start.
fn is_continuation(byte: u8) -> bool {
    byte & 0xC0 == 0x80
}

#[cfg(test)]
#[path = "../../tests/unit/domain/pieces.rs"]
mod tests;
