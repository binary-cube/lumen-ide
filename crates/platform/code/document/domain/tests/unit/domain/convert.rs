use super::*;
use crate::domain::encoding::{decode_as, encode};

/// `bytes` converted in pieces of `size` bytes.
fn converted(bytes: &[u8], encoding: Encoding, size: usize) -> String {
    let mut converter = Converter::new(encoding);
    let mut out = Vec::new();
    let pieces: Vec<&[u8]> = bytes.chunks(size.max(1)).collect();
    if pieces.is_empty() {
        converter.feed(&[], true, &mut out);
    }
    for (i, piece) in pieces.iter().enumerate() {
        converter.feed(piece, i + 1 == pieces.len(), &mut out);
    }
    String::from_utf8(out).expect("UTF-8 out")
}

/// Whatever the pieces' size, the text is what a whole read makes of it.
#[test]
fn a_text_converted_in_pieces_is_the_whole_reads() {
    let text = "ăîș țâ\r\nline two\r\n\r\n😀 a surrogate pair\nlone\rcr\r\n€ end\r";
    for encoding in Encoding::ALL {
        let bytes: Vec<u8> = match encoding {
            Encoding::Latin1 => {
                text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect()
            }
            _ => {
                let mut b = mark(encoding).to_vec();
                encode_into(&mut b, text, (encoding, LineEnding::Lf));
                b
            }
        };
        let whole = decode_as(&bytes, encoding).text;
        for size in [1, 2, 3, 5, 7, 64, 4096] {
            assert_eq!(converted(&bytes, encoding, size), whole, "{encoding:?} in {size}");
        }
    }
}

/// Invalid bytes become U+FFFD, a cut character at the end too.
#[test]
fn invalid_bytes_are_replaced() {
    for size in [1, 2, 4] {
        assert_eq!(converted(b"a\xFFb\xE2\x82", Encoding::Utf8, size), "a\u{FFFD}b\u{FFFD}");
        assert_eq!(converted(b"\xFF\xFEa\0b", Encoding::Utf16Le, size), "a\u{FFFD}");
    }
}

/// Written back in pieces, a text is what the whole encoding makes.
#[test]
fn a_text_written_in_pieces_is_the_whole_encoding() {
    let text = "ăîș\nline two\n😀\n";
    for encoding in Encoding::ALL {
        for line_ending in [LineEnding::Lf, LineEnding::CrLf] {
            let mut out = Vec::new();
            let pieces = ["ăîș\nli", "ne two", "\n😀\n"];
            write_encoded(&mut out, pieces, (encoding, line_ending)).unwrap();
            assert_eq!(out, encode(text, encoding, line_ending), "{encoding:?} {line_ending:?}");
        }
    }
}
