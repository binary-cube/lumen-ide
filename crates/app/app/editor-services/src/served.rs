//! What the window asked its documents' language servers and waits for, and their answers
//! (the project's data: gone with it). Nothing here waits: each [`Reply`] is polled when the
//! servers' module wakes the window ([`ServedRequests::poll`]), its answer kept for the next
//! frame; a question past its grace ([`SERVER_GRACE`], [`DEFINITION_GRACE`]) gets the
//! built-in engine's answer meanwhile, the server's joining it when it comes.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use code_intelligence::servers::{Polled, Reply, ServedCompletion, ServedItem, ServedLocation};
use code_intelligence::{CompletionItem, HoverInfo, SignatureHelp};
use kernel::DocumentId;

/// A file announced to the project's bus: the document, its language and version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announced {
    pub doc: DocumentId,
    pub language: String,
    pub version: u64,
}

/// How long a suggestion list, a hover card or a signature waits for a server before the
/// built-in engine's is shown (the server's joins it when it comes). The servers measured
/// answer completion in 0.5–10 ms (p95 under 6 ms, plan 43a–43d) and a list that appears
/// within ~200 ms still reads as immediate, so a healthy server is never cut short while a
/// silent one (busy indexing, stuck) costs a fifth of a second instead of the request's
/// 10 s timeout.
pub const SERVER_GRACE: Duration = Duration::from_millis(200);

/// How long "Go to Declaration" waits for a server before jumping where the built-in engine
/// says (when it knows: otherwise the server's answer is still waited for). Longer than
/// [`SERVER_GRACE`]: the jump is asked for, a server's first semantic answer may wait for its
/// project to load (vtsls: ~1 s), and jumping twice would be worse than waiting a little.
pub const DEFINITION_GRACE: Duration = Duration::from_millis(1000);

/// The suggestions a server gave for a word's start, filtered as it's typed further.
#[derive(Debug)]
pub struct CompletionCache {
    pub doc: DocumentId,
    pub start: usize,
    pub items: Vec<ServedItem>,
    pub incomplete: bool,
    /// They came after the built-in engine's list was shown for the word: they join it
    /// after its suggestions (nothing moves under the cursor).
    pub late: bool,
    /// Nothing came (an error, a timeout, an empty answer: a server still loading, a
    /// document changed under it): kept only for the document's version it was asked at, so
    /// it isn't asked again at every frame but is at the next edit — never given up for good.
    pub retry: Option<u64>,
}

/// A server's suggestions at the cursor, or what it's waiting for.
#[derive(Debug)]
pub enum Suggested {
    /// Its suggestions and the range they replace (`late`: see [`CompletionCache::late`]).
    Items { items: Vec<CompletionItem>, replace: Range<usize>, late: bool },
    /// Asked, not come yet; `overdue`: past [`SERVER_GRACE`] (the built-in engine's
    /// suggestions are shown meanwhile).
    Waiting { overdue: bool },
}

/// A document's version and a word's start (what highlights are asked for).
pub type HighlightKey = (DocumentId, u64, usize);

/// What the window asked the servers and waits for, and their answers (the project's data:
/// gone with it).
#[derive(Debug, Default)]
pub struct ServedRequests {
    /// The files announced, by path (a file shown in two groups is announced once).
    pub announced: HashMap<PathBuf, Announced>,
    pub completion: Option<(DocumentId, usize, Reply<ServedCompletion>)>,
    pub completion_cache: Option<CompletionCache>,
    /// A completion came: the list is made again at the next frame.
    pub completion_due: bool,
    /// When the pending completion's grace ends (`None`: over, or none pending).
    pub completion_grace: Option<Instant>,
    /// The built-in engine's list was shown while the pending completion was waited for.
    pub completion_shown: bool,
    /// The server let a completion's grace pass and hasn't answered one since: the next
    /// word's list doesn't wait for it.
    pub completion_slow: bool,
    /// The document's version the pending completion was asked at.
    pub completion_version: u64,
    /// When the pending hover card's, signature's, declaration's grace ends.
    pub hover_grace: Option<Instant>,
    pub signature_grace: Option<Instant>,
    pub definition_grace: Option<Instant>,
    pub hover: Option<(DocumentId, usize, Reply<Option<HoverInfo>>)>,
    /// The hover card's answer (the document, the word's start): `None` inside, the server
    /// had nothing to say.
    pub hover_answer: Option<(DocumentId, usize, Option<HoverInfo>)>,
    pub signature: Option<(DocumentId, usize, Reply<Option<SignatureHelp>>)>,
    pub signature_answer: Option<(DocumentId, usize, Option<SignatureHelp>)>,
    pub signature_due: bool,
    pub highlights: Option<(HighlightKey, Reply<Vec<Range<usize>>>)>,
    pub highlights_answer: Option<(HighlightKey, Vec<Range<usize>>)>,
    /// A suggestion accepted being worked out (its import): the document, its version
    /// right after it was inserted.
    pub resolve: Option<(DocumentId, u64, Reply<CompletionItem>)>,
    pub resolved: Option<(DocumentId, u64, CompletionItem)>,
    /// "Go to Declaration" asked: the document and where.
    pub definition: Option<(DocumentId, usize, Reply<Vec<ServedLocation>>)>,
    pub definition_answer: Option<(DocumentId, usize, Vec<ServedLocation>)>,
    /// The document's links asked (once per version, while ⌘ is held), and the answer.
    pub links: Option<(DocumentId, u64, Reply<Vec<code_intelligence::links::DocumentLink>>)>,
    pub links_answer: Option<(DocumentId, u64, Vec<code_intelligence::links::DocumentLink>)>,
    /// The document's declarations asked of its server (a language the built-in engine
    /// has no structure for), at a version, its language.
    pub outline: Option<(DocumentId, u64, String, Reply<Vec<code_intelligence::Symbol>>)>,
    /// The server's declarations of a document at a version (empty: it had none).
    pub outline_answer: Option<(DocumentId, u64, Arc<code_intelligence::FileSymbols>)>,
    /// Bumped by every outline answer (the side panels are given it again).
    pub outline_generation: u64,
}

/// Polls `slot`'s reply: its answer when it came (the slot emptied when it's answered or
/// gone).
fn take<K, T>(slot: &mut Option<(K, usize, Reply<T>)>) -> Option<(K, usize, Option<T>)> {
    let (_, _, reply) = slot.as_mut()?;
    match reply.poll() {
        Polled::Waiting => None,
        Polled::Ready(value) => slot.take().map(|(k, at, _)| (k, at, Some(value))),
        Polled::Gone => slot.take().map(|(k, at, _)| (k, at, None)),
    }
}

/// What came at a poll: something to redraw; the document's links (the link under the
/// mouse looked for again with them).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Came {
    pub changed: bool,
    pub links: bool,
}

impl ServedRequests {
    /// The servers' answers that came, kept for the next frame.
    pub fn poll(&mut self) -> Came {
        let mut came = Came::default();
        came.changed |= self.completion_came();
        if let Some((doc, start, answer)) = take(&mut self.hover) {
            came.changed = true;
            self.hover_grace = None;
            self.hover_answer = Some((doc, start, answer.flatten()));
        }
        if let Some((doc, at, answer)) = take(&mut self.signature) {
            came.changed = true;
            self.signature_grace = None;
            self.signature_due = true;
            self.signature_answer = Some((doc, at, answer.flatten()));
        }
        came.changed |= self.highlights_came();
        came.changed |= self.resolve_came();
        if let Some((doc, at, answer)) = take(&mut self.definition) {
            came.changed = true;
            self.definition_grace = None;
            self.definition_answer = Some((doc, at, answer.unwrap_or_default()));
        }
        if self.links_came() {
            came.links = true;
            came.changed = true;
        }
        came.changed |= self.outline_came();
        came
    }

    /// The completion's answer, when it came: joined to the built-in engine's list shown
    /// for the word (its order stays); none (an error, a timeout, a crash) as if it had
    /// nothing to suggest, the server not asked again for the word.
    fn completion_came(&mut self) -> bool {
        let mut changed = false;
        if let Some((doc, start, answer)) = take(&mut self.completion) {
            changed = true;
            self.completion_due = true;
            self.completion_grace = None;
            if answer.is_some() {
                self.completion_slow = false;
            }
            // Joining the built-in engine's list shown for the word (also when an incomplete
            // list is asked again as it's typed): its order stays.
            let late = std::mem::take(&mut self.completion_shown)
                || self
                    .completion_cache
                    .as_ref()
                    .is_some_and(|c| c.late && c.doc == doc && c.start == start);
            // No answer (an error, a timeout, a crash): as if it had nothing to suggest —
            // the built-in engine's suggestions are shown, the server not asked again for
            // the word (it would fail the same way, on every frame).
            let answer = answer.unwrap_or_default();
            let retry = answer.items.is_empty().then_some(self.completion_version);
            self.completion_cache = Some(CompletionCache {
                doc,
                start,
                items: answer.items,
                incomplete: answer.incomplete,
                late,
                retry,
            });
        }
        changed
    }

    /// The word's highlights, when they came (none: an empty answer, not asked again for
    /// the same word and version).
    fn highlights_came(&mut self) -> bool {
        let mut changed = false;
        if let Some((key, reply)) = self.highlights.as_mut().map(|(k, r)| (*k, r)) {
            match reply.poll() {
                Polled::Waiting => {}
                Polled::Ready(ranges) => {
                    self.highlights = None;
                    self.highlights_answer = Some((key, ranges));
                    changed = true;
                }
                // No answer: none, so it isn't asked again for the same word and version.
                Polled::Gone => {
                    self.highlights = None;
                    self.highlights_answer = Some((key, Vec::new()));
                }
            }
        }
        changed
    }

    /// A completion item resolved, when it came.
    fn resolve_came(&mut self) -> bool {
        let mut changed = false;
        if let Some((doc, version, reply)) = self.resolve.as_mut().map(|(d, v, r)| (*d, *v, r)) {
            match reply.poll() {
                Polled::Waiting => {}
                Polled::Ready(item) => {
                    self.resolve = None;
                    self.resolved = Some((doc, version, item));
                    changed = true;
                }
                Polled::Gone => self.resolve = None,
            }
        }
        changed
    }

    /// The document's links, when they came (none: an empty list).
    fn links_came(&mut self) -> bool {
        let mut changed = false;
        if let Some((doc, version, reply)) = self.links.as_mut().map(|(d, v, r)| (*d, *v, r)) {
            match reply.poll() {
                Polled::Waiting => {}
                Polled::Ready(links) => {
                    self.links = None;
                    self.links_answer = Some((doc, version, links));
                    changed = true;
                }
                Polled::Gone => {
                    self.links = None;
                    self.links_answer = Some((doc, version, Vec::new()));
                }
            }
        }
        changed
    }

    /// The outline, when it came (none: an empty one for this version, asked again at the
    /// next).
    fn outline_came(&mut self) -> bool {
        let mut changed = false;
        if let Some((doc, version, language, reply)) = self.outline.as_mut() {
            let answer = match reply.poll() {
                Polled::Waiting => None,
                Polled::Ready(symbols) => Some(symbols),
                // No answer: none for this version (asked again at the next one).
                Polled::Gone => Some(Vec::new()),
            };
            if let Some(symbols) = answer {
                let file = code_intelligence::FileSymbols {
                    language: Arc::from(language.as_str()),
                    namespace: None,
                    uses: Vec::new(),
                    symbols,
                };
                self.outline_answer = Some((*doc, *version, Arc::new(file)));
                self.outline = None;
                self.outline_generation += 1;
                changed = true;
            }
        }
        changed
    }

    /// When a question asked of a server is next looked at without its answer (its grace
    /// ends: the built-in engine's answer is shown then).
    pub fn deadline(&self) -> Option<Instant> {
        [
            self.completion.as_ref().and(self.completion_grace),
            self.hover.as_ref().and(self.hover_grace),
            self.signature.as_ref().and(self.signature_grace),
            self.definition.as_ref().and(self.definition_grace),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// A hover card is waited for from a server, within its grace.
    pub fn hover_waiting(&self) -> bool {
        self.hover.is_some() && self.hover_grace.is_some_and(|at| kernel::time::now() < at)
    }
}

#[cfg(test)]
#[path = "../tests/unit/served.rs"]
mod tests;
