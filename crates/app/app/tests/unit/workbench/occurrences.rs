use super::*;

const PLAIN: WordChars = WordChars("");

fn buffer(text: &str) -> TextBuffer {
    TextBuffer::new(text)
}

/// Only the word standing alone counts: not inside a longer word, not beside a word
/// character of the language.
#[test]
fn only_whole_words_are_found() {
    let text = buffer("id ids id_x $id id\nxid id");
    let found = places(&text, ("id", PLAIN), 0..text.len());
    let starts: Vec<usize> = found.iter().map(|r| r.start).collect();
    assert_eq!(starts, [0, 13, 16, 23]);
    // `$` is a word character of the language: `$id` isn't the word `id`.
    let found = places(&text, ("id", WordChars("$")), 0..text.len());
    assert_eq!(found.iter().map(|r| r.start).collect::<Vec<_>>(), [0, 16, 23]);
}

/// The lines shown are searched alone, the word's neighbors outside them still asked: the
/// same places as the whole search's, there.
#[test]
fn the_lines_shown_give_the_same_places_as_the_whole() {
    let text = buffer("an id\nid here\nxid id ab\nid");
    let shown = 6..23;
    let whole: Vec<_> = places(&text, ("id", PLAIN), 0..text.len())
        .into_iter()
        .filter(|r| r.start >= shown.start && r.end <= shown.end)
        .collect();
    assert_eq!(places_within(&text, ("id", PLAIN), shown), whole);
    // Cut in the middle of a word: its neighbor beyond the edge says it isn't the word.
    assert!(places_within(&text, ("id", PLAIN), 15..17).is_empty(), "`xid` cut to `id`");
}

/// A single occurrence is the selection itself: nothing lit.
#[test]
fn a_single_occurrence_is_not_lit() {
    assert!(worth(std::iter::once(0..2).collect()).is_empty());
    assert_eq!(worth(vec![0..2, 5..7]).len(), 2);
}

/// The words are letters, digits, `_` and the language's own characters.
#[test]
fn a_word_is_made_of_the_languages_characters() {
    assert!(PLAIN.is_word("user_id2"));
    assert!(!PLAIN.is_word("a-b") && WordChars("-").is_word("a-b"));
    assert!(!PLAIN.is_word(""));
}
