use std::sync::Arc;

use proptest::prelude::*;

use super::*;
use crate::domain::buffer::TextBuffer;

/// Bytes held in memory, standing for a mapped file.
#[derive(Debug)]
struct Held(Vec<u8>);

impl TextSource for Held {
    fn bytes(&self) -> &[u8] {
        &self.0
    }
}

fn over(text: &str) -> TextBuffer {
    TextBuffer::over(Arc::new(Held(text.as_bytes().to_vec()))).expect("UTF-8")
}

/// Every answer of the two buffers is the same (`what`: the step, said on a failure).
fn same(rope: &TextBuffer, pieces: &TextBuffer, what: &str) {
    let text = rope.text();
    assert_eq!(pieces.text(), text, "{what}");
    assert_eq!(pieces.len(), rope.len(), "{what}");
    assert_eq!(pieces.line_count(), rope.line_count(), "{what}");
    for line in 0..=rope.line_count() {
        assert_eq!(pieces.line_start(line), rope.line_start(line), "{what}: start of {line}");
        assert_eq!(pieces.line_len(line), rope.line_len(line), "{what}: length of {line}");
        assert_eq!(pieces.line_text(line), rope.line_text(line), "{what}: line {line}");
    }
    for offset in 0..=text.len() + 1 {
        assert_eq!(pieces.line_of(offset), rope.line_of(offset), "{what}: line of {offset}");
        let floor = rope.floor_char_boundary(offset);
        assert_eq!(pieces.floor_char_boundary(offset), floor, "{what}: floor {offset}");
        assert_eq!(pieces.char_after(floor), rope.char_after(floor), "{what}: after {offset}");
        assert_eq!(pieces.char_before(floor), rope.char_before(floor), "{what}: before {offset}");
        assert_eq!(pieces.snapshot().chunk_from(offset).first(), text.as_bytes().get(offset));
    }
    let snap = (rope.snapshot(), pieces.snapshot());
    assert_eq!(
        snap.1.slice(1..text.len().saturating_sub(1)),
        snap.0.slice(1..text.len().saturating_sub(1))
    );
    assert_eq!(pieces.char_count(0..text.len()), rope.char_count(0..text.len()), "{what}");
    let (a, b) =
        (rope.floor_char_boundary(text.len() / 3), rope.floor_char_boundary(text.len() * 2 / 3));
    assert_eq!(pieces.char_count(a..b), rope.char_count(a..b), "{what}: chars in {a}..{b}");
    for needle in ["a", "\n", "ș", "ab"] {
        assert_eq!(pieces.find_all(needle), rope.find_all(needle), "{what}: {needle:?}");
    }
}

#[test]
fn a_files_text_reads_as_the_rope_reads_it() {
    for text in ["", "a", "\n", "ab\nșt\n", "one\ntwo\n\nthree", "ț\nșș\n\n"] {
        same(&TextBuffer::new(text), &over(text), text);
    }
}

/// Lines across the index's blocks, chunks no longer than their cap and never cut inside a
/// character (a 2-byte `ș` straddling each cut).
#[test]
fn a_large_text_is_read_in_chunks_cut_on_characters() {
    let line = "ș".repeat(700) + "\n";
    let text = line.repeat(300);
    let b = over(&text);
    assert_eq!(b.line_count(), 301);
    assert_eq!(b.line_start(123), 123 * line.len());
    assert_eq!(b.line_of(200 * line.len() + 5), 200);
    assert_eq!(b.line_text(299), line.trim_end());
    assert_eq!(b.char_count(0..b.len()), 300 * 701);
    assert_eq!(b.char_count(line.len()..2 * line.len()), 701);
    // The index and nothing of the text: a few bytes per block.
    assert!(b.held() < text.len() / 100, "{}", b.held());
    let chunks: Vec<&str> = b.chunks().collect();
    assert!(chunks.len() > 1 && chunks.iter().all(|c| c.len() <= 64 * 1024));
    assert_eq!(chunks.concat(), text);
}

#[test]
fn bytes_that_arent_utf8_are_refused() {
    let latin = Arc::new(Held(vec![b'a', 0xE9, b'\n']));
    assert_eq!(TextBuffer::over(latin).err(), Some(SourceError::NotUtf8));
}

/// Typing at the end grows one piece; a snapshot keeps its text while the buffer changes.
#[test]
fn edits_lay_over_the_original() {
    let mut b = over("hello\nworld\n");
    let snap = b.snapshot();
    for (i, c) in "abc\nd".chars().enumerate() {
        b.replace(6 + i..6 + i, &c.to_string());
    }
    assert_eq!(b.text(), "hello\nabc\ndworld\n");
    assert_eq!(b.line_count(), 4);
    b.replace(0..b.len(), "");
    assert_eq!((b.text().as_str(), b.line_count()), ("", 1));
    assert_eq!(snap.slice(0..100), "hello\nworld\n");
}

/// A text the source holds no longer (a file truncated under its map): read as far as it
/// goes, never a panic.
#[test]
fn a_source_shorter_than_its_index_is_read_as_far_as_it_goes() {
    #[derive(Debug)]
    struct Shrinking(std::sync::Mutex<usize>, Vec<u8>);
    impl TextSource for Shrinking {
        fn bytes(&self) -> &[u8] {
            let len = *self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            &self.1[..len]
        }
    }
    let source = Arc::new(Shrinking(std::sync::Mutex::new(12), b"hello\nworld\n".to_vec()));
    let b = TextBuffer::over(Arc::clone(&source) as Arc<dyn TextSource>).expect("UTF-8");
    *source.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = 3;
    let _ = (b.text(), b.line_text(1), b.line_of(10), b.char_after(8), b.snapshot().chunk_from(9));
}

/// An edit: a range and what replaces it, as fractions of the text (any length).
fn edit() -> impl Strategy<Value = (f64, f64, String)> {
    (0.0..=1.0f64, 0.0..=0.2f64, "[aș\n]{0,6}")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Any edits, applied to a rope and to the pieces over the same text, leave both saying
    /// the same at every step.
    #[test]
    fn pieces_answer_as_the_rope_after_any_edits(
        start in "[ab\nș]{0,40}",
        edits in proptest::collection::vec(edit(), 1..12),
    ) {
        let mut rope = TextBuffer::new(&start);
        let mut pieces = over(&start);
        for (at, width, text) in edits {
            let len = rope.len() as f64;
            let from = rope.floor_char_boundary((at * len) as usize);
            let to = rope.floor_char_boundary(from + (width * len) as usize).max(from);
            rope.replace(from..to, &text);
            pieces.replace(from..to, &text);
            same(&rope, &pieces, &format!("{from}..{to} ← {text:?}"));
        }
    }
}

/// What a large text costs, read whole into a rope and kept outside as pieces: run with
/// `cargo test -p document --release --lib -- --ignored --nocapture costs`.
#[test]
#[ignore = "a measurement, not a check"]
fn costs_of_a_large_text() {
    let line =
        "2026-12-05T10:00:00Z INFO request served path=/api/items status=200 elapsed_ms=12\n";
    for mb in [60usize, 500] {
        let text = line.repeat(mb * 1024 * 1024 / line.len());
        let held: Arc<dyn TextSource> = Arc::new(Held(text.as_bytes().to_vec()));
        let started = kernel::time::now();
        let rope = TextBuffer::new(&text);
        let rope_ms = kernel::time::since(started).as_secs_f64() * 1e3;
        let started = kernel::time::now();
        let pieces = TextBuffer::over(held).expect("UTF-8");
        let pieces_ms = kernel::time::since(started).as_secs_f64() * 1e3;
        let lines = pieces.line_count();
        let started = kernel::time::now();
        let mut out = String::new();
        for i in 0..10_000 {
            pieces.write_line((i * 7919) % lines, &mut out);
        }
        let line_us = kernel::time::since(started).as_secs_f64() * 1e6 / 10_000.0;
        let started = kernel::time::now();
        for i in 0..10_000 {
            let _ = pieces.line_of((i * 104_729) % pieces.len());
        }
        let line_of_us = kernel::time::since(started).as_secs_f64() * 1e6 / 10_000.0;
        let find = |pattern: &str| {
            let q = crate::domain::search::SearchQuery {
                pattern: pattern.into(),
                ..Default::default()
            };
            let matcher = crate::domain::search::Matcher::new(&q).ok().flatten();
            let started = kernel::time::now();
            let found = matcher.map_or(0, |m| m.find_all(&pieces).len());
            (found, kernel::time::since(started).as_secs_f64() * 1e3)
        };
        let (absent, rare) = (find("status=500"), find("elapsed_ms=12"));
        println!(
            "{mb} MB find: none {:.0} ms; on every line {} in {:.0} ms",
            absent.1, rare.0, rare.1
        );
        println!(
            "{mb} MB, {lines} lines: rope {rope_ms:.0} ms; pieces {pieces_ms:.0} ms, a line read {line_us:.2} µs, line_of {line_of_us:.2} µs"
        );
        drop(rope);
    }
}

/// Searched in blocks of lines, a large file's text gives what the rope's search line by line
/// gives: anchors, word boundaries, cases, matches at the blocks' edges.
#[test]
fn a_large_files_search_finds_what_the_lines_have() {
    use crate::domain::search::{Matcher, SearchQuery};
    let line = |i: usize| {
        format!("{i} served path=/a status={} ok\n", if i.is_multiple_of(97) { 500 } else { 200 })
    };
    let text: String = (0..20_000).map(line).collect::<String>() + "tail served";
    let (rope, pieces) = (TextBuffer::new(&text), over(&text));
    let query = |pattern: &str, regex: bool| SearchQuery {
        pattern: pattern.into(),
        regex,
        case_sensitive: false,
        whole_word: false,
    };
    for q in [
        query("status=500", false),
        query("SERVED", false),
        query("^1\\d* ", true),
        query("ok$", true),
        query("\\bpath\\b", true),
        query("\\Atail", true),
        query("absent", false),
    ] {
        let matcher = Matcher::new(&q).expect("valid").expect("a pattern");
        assert_eq!(matcher.find_all(&pieces), matcher.find_all(&rope), "{}", q.pattern);
    }
}

/// A file written on (a log) is taken as its text grown: read as an index made anew reads it,
/// only while the text is its file's unchanged, and only when it starts with it.
#[test]
fn a_grown_file_reads_as_one_indexed_anew() {
    let start: String = (0..3000).map(|i| format!("line {i} ăș\n")).collect();
    let more: String = (3000..5000).map(|i| format!("line {i} €\n")).collect();
    let buffer = over(&start);
    let whole = format!("{start}{more}");
    let grown = buffer.grown(Arc::new(Held(whole.clone().into_bytes()))).expect("grown").unwrap();
    same(&TextBuffer::new(&whole), &grown, "grown");
    // A last line written on (no newline yet when it was read).
    let partial = over("a\nhalf");
    let grown = partial.grown(Arc::new(Held(b"a\nhalf line\nnext".to_vec()))).unwrap().unwrap();
    same(&TextBuffer::new("a\nhalf line\nnext"), &grown, "the last line written on");
    // Not the same text at its end, shorter, or edited: not grown.
    let changed = format!("{}X{more}", &start[..start.len() - 1]);
    assert!(buffer.grown(Arc::new(Held(changed.into_bytes()))).is_none());
    assert!(buffer.grown(Arc::new(Held(b"line".to_vec()))).is_none());
    let mut edited = over(&start);
    edited.replace(0..0, "x");
    assert!(edited.grown(Arc::new(Held(whole.into_bytes()))).is_none());
}

/// A text whose last block starts inside a character (a block is bytes, not characters)
/// grows as any other; one changed at its start isn't taken as grown.
#[test]
fn a_block_inside_a_character_grows() {
    let start = format!("{}ă\n", "a".repeat(4095));
    let buffer = over(&start);
    let whole = format!("{start}more ș\n");
    let grown = buffer.grown(Arc::new(Held(whole.clone().into_bytes()))).expect("grown").unwrap();
    same(&TextBuffer::new(&whole), &grown, "grown past a cut character");
    let rewritten = format!("b{}", &whole[1..]);
    assert!(buffer.grown(Arc::new(Held(rewritten.into_bytes()))).is_none(), "its start changed");
}

/// A document following its file: grown, told as an insertion at the end and the cursor at
/// the end following it; replaced, its history begun anew and the cursor kept in it.
#[test]
fn a_document_follows_its_file() {
    use crate::{Document, Encoding, LineEnding, Selection, Selections};
    let format = (Encoding::Utf8, LineEnding::Lf);
    let mut doc =
        Document::over("/a.log".into(), Arc::new(Held(b"a\nb\n".to_vec())), format).unwrap();
    doc.set_selections(Selections::single(Selection::cursor(4)));
    let version = doc.version();
    let grown = doc.buffer().grown(Arc::new(Held(b"a\nb\nc\n".to_vec()))).unwrap().unwrap();
    doc.follow(grown, (format, true));
    assert_eq!(doc.buffer().line_text(2), "c");
    assert_eq!(doc.selections().primary().head, 6, "the cursor at the end follows");
    let change = doc.changes_since(version).unwrap();
    assert_eq!((change[0].start, change[0].old_end, change[0].new_end), (4, 4, 6));
    assert!(!doc.is_dirty());
    doc.set_selections(Selections::single(Selection::cursor(1)));
    let other = TextBuffer::over(Arc::new(Held(b"x\n".to_vec()))).unwrap();
    doc.follow(other, ((Encoding::Utf8, LineEnding::CrLf), false));
    assert_eq!(doc.selections().primary().head, 1, "kept where it was");
    assert_eq!(doc.line_ending(), LineEnding::CrLf);
    assert!(!doc.is_dirty());
}
