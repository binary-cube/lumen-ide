//! The selected word's occurrences, lit in the editor and marked beside its scrollbar.
//!
//! They're searched again when the selection becomes another word. The search goes over the
//! rope's chunks (`TextBuffer::find`): nothing of the text is copied.
//!
//! - **A small document** (under [`ON_WORKER`]) is searched here, whole: a fraction of a
//!   millisecond.
//! - **A large one** is searched here only on the lines shown, so what's on screen is lit in
//!   the same frame. The whole document is searched on a worker, and its answer (the
//!   scrollbar's marks, the count) is taken at the next wake. A search a newer selection
//!   replaced before it started is let go without searching: dragging a selection over a
//!   large file leaves at most the one running and the latest waiting.

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use document::TextBuffer;

use super::*;

/// Documents at least this large (bytes) have their whole search on a worker: a frame's
/// search of a 60 MB log took 61 ms on the UI thread (plan 107).
pub(in crate::workbench) const ON_WORKER: usize = 1 << 20;

/// At most this many occurrences are kept (more say nothing more to the eye).
const MOST: usize = 5000;

/// The worker searching them.
const THREAD: &str = "occurrences";

/// What a word is made of in a language: letters, digits, `_` and the language's own.
#[derive(Debug, Clone, Copy)]
pub(in crate::workbench) struct WordChars(pub &'static str);

impl WordChars {
    pub fn has(self, c: char) -> bool {
        c.is_alphanumeric() || c == '_' || self.0.contains(c)
    }

    /// Whether `word` is a whole word of these characters.
    pub fn is_word(self, word: &str) -> bool {
        !word.is_empty() && word.chars().all(|c| self.has(c))
    }
}

/// The occurrences' key: the document's version and the word.
pub(in crate::workbench) type WordKey = (u64, String);

/// A whole search's answer: the document, its key, the occurrences.
pub(in crate::workbench) type FoundWords = (DocumentId, WordKey, Vec<Range<usize>>);

/// Whether `word` at `at` stands alone: no word character just before or after it.
fn alone(buffer: &TextBuffer, at: &Range<usize>, chars: WordChars) -> bool {
    !buffer.char_before(at.start).is_some_and(|c| chars.has(c))
        && !buffer.char_after(at.end).is_some_and(|c| chars.has(c))
}

/// Every whole `word` of `buffer` from `range.start`, ending by `range.end` (at most
/// [`MOST`]).
pub(in crate::workbench) fn places(
    buffer: &TextBuffer,
    (word, chars): (&str, WordChars),
    range: Range<usize>,
) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = range.start;
    while found.len() < MOST {
        let Some(start) = buffer.find(word, from) else { break };
        let at = start..start + word.len();
        if at.end > range.end {
            break;
        }
        from = at.end;
        if alone(buffer, &at, chars) {
            found.push(at);
        }
    }
    found
}

/// Every whole `word` among the lines in `range` (the lines shown): their text taken once,
/// the edges' neighbors asked of the buffer.
pub(in crate::workbench) fn places_within(
    buffer: &TextBuffer,
    (word, chars): (&str, WordChars),
    range: Range<usize>,
) -> Vec<Range<usize>> {
    let shown = buffer.slice(range.clone());
    shown
        .match_indices(word)
        .map(|(i, _)| range.start + i..range.start + i + word.len())
        .filter(|at| alone(buffer, at, chars))
        .take(MOST)
        .collect()
}

/// A single occurrence (the selected one) isn't worth lighting.
pub(in crate::workbench) fn worth(mut found: Vec<Range<usize>>) -> Vec<Range<usize>> {
    if found.len() < 2 {
        found.clear();
    }
    found
}

/// Where a tab's whole search is sent (the workbench's channel and waker).
pub(in crate::workbench) struct WordSink {
    tx: std::sync::mpsc::Sender<FoundWords>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// A whole search handed to the worker: its document, its key and what to search.
pub(in crate::workbench) struct WordSearch {
    pub id: DocumentId,
    pub key: WordKey,
    pub buffer: TextBuffer,
    pub chars: WordChars,
    /// The tab's latest search: this one runs only while it's still that one.
    pub latest: Arc<AtomicU64>,
}

impl WordSink {
    /// Whether whole searches go to a worker (a window to wake); without one (tests,
    /// snapshots) they're done at once.
    pub fn on_worker(&self) -> bool {
        self.waker.is_some()
    }

    /// Searches the whole document on the worker, unless a newer search replaced this one
    /// before it started.
    pub fn start(&self, search: WordSearch) {
        let Some(waker) = self.waker.clone() else { return };
        let ticket = search.latest.fetch_add(1, Ordering::Relaxed) + 1;
        let tx = self.tx.clone();
        kernel::work::run(THREAD, move || {
            if search.latest.load(Ordering::Relaxed) != ticket {
                return;
            }
            let WordSearch { id, key, buffer, chars, .. } = search;
            let found = places(&buffer, (&key.1, chars), 0..buffer.len());
            if tx.send((id, key, worth(found))).is_ok() {
                waker();
            }
        });
    }
}

impl Tab {
    /// The occurrences of the selected word (a double click, a selection of one word), lit
    /// as long as it stays selected: searched again only for another word or version.
    pub(super) fn sync_occurrences(&mut self, support: &LanguageSupport, sink: &WordSink) {
        let selections = self.doc.selections();
        let selection = selections.primary().range();
        const LONGEST: usize = 128;
        let word = if selections.len() == 1 && !selection.is_empty() && selection.len() <= LONGEST {
            self.doc.buffer().slice(selection)
        } else {
            String::new()
        };
        let language = self.syntax.language().clone();
        let chars = WordChars(support.languages.get(&language).map_or("", |l| l.word_chars));
        let key = chars.is_word(&word).then(|| (self.doc.version(), word));
        if key == self.occurrences_key {
            return;
        }
        self.occurrences.clear();
        self.occurrences_key.clone_from(&key);
        self.marks_generation += 1;
        let Some(key) = key else { return };
        let buffer = self.doc.buffer();
        if buffer.len() < ON_WORKER || !sink.on_worker() {
            self.occurrences = worth(places(buffer, (&key.1, chars), 0..buffer.len()));
            return;
        }
        // What's on screen now, the whole document on the worker.
        let shown = self.view.visible_bytes(&self.doc, &self.folds);
        self.occurrences = worth(places_within(buffer, (&key.1, chars), shown));
        let id = self.doc.id();
        let latest = Arc::clone(&self.occurrences_latest);
        sink.start(WordSearch { id, key, buffer: buffer.clone(), chars, latest });
    }
}

impl Workbench {
    pub(in crate::workbench) fn word_sink(&self) -> WordSink {
        WordSink { tx: self.words.0.clone(), waker: self.waker.as_ref().map(|w| Arc::clone(&w.0)) }
    }

    /// The whole searches answered: the occurrences of the tabs still showing that word.
    /// `true`: a redraw.
    pub fn poll_occurrences(&mut self) -> bool {
        let done: Vec<FoundWords> = self.words.1.try_iter().collect();
        let mut changed = false;
        for (id, key, found) in done {
            for tab in all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
                if tab.doc.id() != id || tab.occurrences_key.as_ref() != Some(&key) {
                    continue;
                }
                tab.occurrences.clone_from(&found);
                tab.marks_generation += 1;
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
#[path = "../../tests/unit/workbench/occurrences.rs"]
mod tests;
