//! A large file's text converted as it streams: its bytes in any encoding and with any line
//! terminator in, UTF-8 with `\n` lines out (what a text over a file reads), a piece at a
//! time; and back, written as the file's encoding wants. Only a few bytes are carried from
//! one piece to the next (a character cut in two, a `\r` waiting for its `\n`).

use std::io;

use super::encoding::{Encoding, LineEnding};

/// The bytes a file's text is converted in, at a time.
pub const CONVERT_PIECE: usize = 1024 * 1024;

/// A file's bytes turned into UTF-8 with `\n` lines, piece by piece (see the module's doc).
/// An adapter: any file's encoding made the text's own, so the piece table knows one format.
/// Invalid sequences become U+FFFD, as a whole read makes them.
#[derive(Debug)]
pub struct Converter {
    encoding: Encoding,
    /// The bytes of a character cut at the last piece's end.
    carry: Vec<u8>,
    /// The last piece ended with a `\r` (written once the next byte shows it isn't a `\r\n`).
    cr: bool,
    /// Its mark (BOM) is behind.
    started: bool,
    /// An invalid sequence was met (made U+FFFD).
    invalid: bool,
}

impl Converter {
    /// A converter of a file in `encoding`.
    pub fn new(encoding: Encoding) -> Self {
        Self { encoding, carry: Vec::new(), cr: false, started: false, invalid: false }
    }

    /// An invalid sequence was met so far (a UTF-8 file that isn't: read as Latin-1 instead,
    /// as a whole read takes it).
    pub fn met_invalid(&self) -> bool {
        self.invalid
    }

    /// The file's next bytes converted and appended to `out`; `last`: they end the file.
    pub fn feed(&mut self, input: &[u8], last: bool, out: &mut Vec<u8>) {
        let joined;
        let mut bytes = if self.carry.is_empty() {
            input
        } else {
            self.carry.extend_from_slice(input);
            joined = std::mem::take(&mut self.carry);
            joined.as_slice()
        };
        if !self.started {
            if bytes.len() < 3 && !last {
                self.carry.extend_from_slice(bytes);
                return;
            }
            self.started = true;
            bytes = strip_mark(bytes, self.encoding);
        }
        let mut text = String::with_capacity(bytes.len());
        let rest = match self.encoding {
            Encoding::Utf8 | Encoding::Utf8Bom => {
                let (rest, invalid) = utf8_into(bytes, last, &mut text);
                self.invalid |= invalid;
                rest
            }
            Encoding::Latin1 => {
                text.extend(bytes.iter().map(|&b| char::from(b)));
                &[][..]
            }
            Encoding::Utf16Le => utf16_into((bytes, last), u16::from_le_bytes, &mut text),
            Encoding::Utf16Be => utf16_into((bytes, last), u16::from_be_bytes, &mut text),
        };
        self.carry.extend_from_slice(rest);
        self.lines_into(&text, last, out);
    }

    /// `text` with its `\r\n` made `\n` appended to `out` (a `\r` at its end kept for the
    /// next piece, unless it's the last).
    fn lines_into(&mut self, text: &str, last: bool, out: &mut Vec<u8>) {
        let mut text = text;
        // Nothing yet (a character still cut): a waiting `\r` waits on.
        if text.is_empty() && !last {
            return;
        }
        if std::mem::take(&mut self.cr) && !text.starts_with('\n') {
            out.push(b'\r');
        }
        if !last && let Some(head) = text.strip_suffix('\r') {
            self.cr = true;
            text = head;
        }
        let mut parts = text.split("\r\n");
        if let Some(first) = parts.next() {
            out.extend_from_slice(first.as_bytes());
        }
        for part in parts {
            out.push(b'\n');
            out.extend_from_slice(part.as_bytes());
        }
        if last && self.cr {
            out.push(b'\r');
            self.cr = false;
        }
    }
}

/// `bytes` without `encoding`'s mark at their start.
fn strip_mark(bytes: &[u8], encoding: Encoding) -> &[u8] {
    let mark: &[u8] = match encoding {
        Encoding::Utf8 | Encoding::Utf8Bom => &[0xEF, 0xBB, 0xBF],
        Encoding::Utf16Le => &[0xFF, 0xFE],
        Encoding::Utf16Be => &[0xFE, 0xFF],
        Encoding::Latin1 => &[],
    };
    bytes.strip_prefix(mark).unwrap_or(bytes)
}

/// `bytes` as UTF-8 pushed to `text`; what's left: a character cut at their end.
fn utf8_into<'a>(mut bytes: &'a [u8], last: bool, text: &mut String) -> (&'a [u8], bool) {
    let mut invalid = false;
    loop {
        match std::str::from_utf8(bytes) {
            Ok(valid) => {
                text.push_str(valid);
                return (&[], invalid);
            }
            Err(e) => {
                let (valid, after) = bytes.split_at(e.valid_up_to());
                text.push_str(std::str::from_utf8(valid).unwrap_or_default());
                match e.error_len() {
                    Some(bad) => {
                        text.push(char::REPLACEMENT_CHARACTER);
                        invalid = true;
                        bytes = &after[bad..];
                    }
                    None if last => {
                        text.push(char::REPLACEMENT_CHARACTER);
                        return (&[], true);
                    }
                    None => return (after, invalid),
                }
            }
        }
    }
}

/// `bytes` as UTF-16 pushed to `text`; what's left: an odd byte or a surrogate's first half
/// at their end.
fn utf16_into<'a>(
    (bytes, last): (&'a [u8], bool),
    from_bytes: fn([u8; 2]) -> u16,
    text: &mut String,
) -> &'a [u8] {
    let (pairs, odd) = bytes.as_chunks::<2>();
    let mut whole = pairs.len();
    // A high surrogate at the end waits for its other half.
    if !last && pairs.last().is_some_and(|&p| (0xD800..0xDC00).contains(&from_bytes(p))) {
        whole -= 1;
    }
    let units = pairs[..whole].iter().map(|&p| from_bytes(p));
    text.extend(char::decode_utf16(units).map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER)));
    if last {
        if !odd.is_empty() {
            text.push(char::REPLACEMENT_CHARACTER);
        }
        return &[];
    }
    &bytes[whole * 2..]
}

/// `encoding`'s mark, written at a file's start.
pub fn mark(encoding: Encoding) -> &'static [u8] {
    match encoding {
        Encoding::Utf8Bom => &[0xEF, 0xBB, 0xBF],
        Encoding::Utf16Le => &[0xFF, 0xFE],
        Encoding::Utf16Be => &[0xFE, 0xFF],
        Encoding::Utf8 | Encoding::Latin1 => &[],
    }
}

/// `text` (a piece of a document's) encoded as `format` wants and appended to `out`, without
/// the mark. Characters outside Latin-1 become `?` there (the caller checked first).
pub fn encode_into(out: &mut Vec<u8>, text: &str, (encoding, line_ending): (Encoding, LineEnding)) {
    let push = |out: &mut Vec<u8>, text: &str| match encoding {
        Encoding::Utf8 | Encoding::Utf8Bom => out.extend_from_slice(text.as_bytes()),
        Encoding::Utf16Le => out.extend(text.encode_utf16().flat_map(u16::to_le_bytes)),
        Encoding::Utf16Be => out.extend(text.encode_utf16().flat_map(u16::to_be_bytes)),
        Encoding::Latin1 => {
            out.extend(text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')));
        }
    };
    match line_ending {
        LineEnding::Lf => push(out, text),
        LineEnding::CrLf => {
            for (i, line) in text.split('\n').enumerate() {
                if i > 0 {
                    push(out, "\r\n");
                }
                push(out, line);
            }
        }
    }
}

/// A text in pieces (a buffer's chunks) written to `to` in `format`, its mark first: never
/// more than about a piece encoded at a time.
pub fn write_encoded<'a>(
    to: &mut dyn io::Write,
    chunks: impl IntoIterator<Item = &'a str>,
    format: (Encoding, LineEnding),
) -> io::Result<()> {
    to.write_all(mark(format.0))?;
    let mut out = Vec::new();
    for chunk in chunks {
        out.clear();
        encode_into(&mut out, chunk, format);
        to.write_all(&out)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/domain/convert.rs"]
mod tests;
