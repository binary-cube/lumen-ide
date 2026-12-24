//! The workbench's parts that the editing goes through: the tabs' history, when the text was
//! last edited, the syntax's worker and colors, what the workers send back.

use super::super::*;

/// The files gone back from and forward to, newest last.
#[derive(Default)]
pub(in crate::workbench) struct History {
    /// The history of active tabs, for the ← → buttons (closed documents are skipped).
    pub(in crate::workbench) back: Vec<DocumentId>,
    pub(in crate::workbench) forward: Vec<DocumentId>,
}

impl History {
    /// The active tab left for another (`from`): it goes back there; forward is forgotten.
    pub(in crate::workbench) fn left(&mut self, from: DocumentId) {
        push_history(&mut self.back, from);
        self.forward.clear();
    }

    /// One step back (or `forward`): the first document on the way still open (`open` says
    /// where its tab is), the one left (`current`) put on the other way. `None`: none open.
    pub(in crate::workbench) fn step(
        &mut self,
        forward: bool,
        current: Option<DocumentId>,
        open: impl Fn(DocumentId) -> Option<usize>,
    ) -> Option<usize> {
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        while let Some(id) = from.pop() {
            if let Some(i) = open(id) {
                if let Some(current) = current {
                    push_history(to, current);
                }
                return Some(i);
            }
        }
        None
    }

    /// Whether a step back (or `forward`) reaches a document still open.
    pub(in crate::workbench) fn can_go(
        &self,
        forward: bool,
        open: impl Fn(&DocumentId) -> bool,
    ) -> bool {
        if forward { self.forward.iter().any(open) } else { self.back.iter().any(open) }
    }
}

/// At most this many steps back / forward in the tab history.
const HISTORY: usize = 100;

/// `id` added to a way through the tabs, the oldest let go past [`HISTORY`].
fn push_history(history: &mut Vec<DocumentId>, id: DocumentId) {
    history.push(id);
    if history.len() > HISTORY {
        history.remove(0);
    }
}

impl std::fmt::Debug for History {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("History").finish_non_exhaustive()
    }
}

/// When the text was last edited, and when a locked file's hint was last shown.
#[derive(Default)]
pub(in crate::workbench) struct EditMoments {
    /// When the text was last changed (automatic saving waits for a pause).
    pub(in crate::workbench) last: Option<std::time::Instant>,
    /// When a locked tab's edit was last refused with a word to the user (said once a
    /// while, not on every key).
    pub(in crate::workbench) lock_hint: Option<std::time::Instant>,
}

impl EditMoments {
    /// Whether a locked file's hint may show now (none shown for `every`): if so, it's shown.
    pub(in crate::workbench) fn lock_hint_due(&mut self, every: std::time::Duration) -> bool {
        let now = kernel::time::now();
        if self.lock_hint.is_some_and(|at| now.duration_since(at) < every) {
            return false;
        }
        self.lock_hint = Some(now);
        true
    }
}

impl std::fmt::Debug for EditMoments {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditMoments").finish_non_exhaustive()
    }
}

/// The syntax worker, and when the open files' trees were last swept.
pub(in crate::workbench) struct SyntaxWork {
    /// Background parsing; without it (e.g. `--snapshot`), parsing is synchronous.
    pub(in crate::workbench) worker: Option<SyntaxWorker>,
    /// The last sweep for unseen tabs' syntax trees (see `release_unseen_syntax`).
    pub(in crate::workbench) swept: std::time::Instant,
}

impl Default for SyntaxWork {
    fn default() -> Self {
        Self { worker: None, swept: kernel::time::now() }
    }
}

impl SyntaxWork {
    /// At most this often, the tabs not on screen let their syntax trees go.
    const SWEEP_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

    /// Whether the unseen tabs' trees are to be let go now (at most every
    /// [`Self::SWEEP_EVERY`]): if so, the sweep is counted from now.
    pub(in crate::workbench) fn sweep_due(&mut self) -> bool {
        if kernel::time::since(self.swept) < Self::SWEEP_EVERY {
            return false;
        }
        self.swept = kernel::time::now();
        true
    }
}

impl std::fmt::Debug for SyntaxWork {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyntaxWork").finish_non_exhaustive()
    }
}

/// The syntax colors: the highlighter, the spans and colors of the text shown, the scopes' styles kept, the levels warmed and the language they're for.
pub(in crate::workbench) struct Highlighting {
    pub(in crate::workbench) highlighter: Highlighter,
    pub(in crate::workbench) spans: Vec<HighlightSpan>,
    pub(in crate::workbench) colors: Vec<ColorSpan>,
    /// The color of each syntax capture in the active theme (cleared when the theme changes).
    pub(in crate::workbench) scope_colors: HashMap<ScopeKey, Option<ScopeStyle>>,
    /// The environment's look (`code::levels::warm_generation`) the project's levels were loaded
    /// with.
    pub(in crate::workbench) levels_warmed: u64,
    /// The language version picker (popover from the status bar) and its language.
    pub(in crate::workbench) level_language: Option<LanguageId>,
}

impl Default for Highlighting {
    fn default() -> Self {
        Self {
            highlighter: Highlighter::new(),
            spans: Vec::new(),
            colors: Vec::new(),
            scope_colors: HashMap::new(),
            levels_warmed: 0,
            level_language: None,
        }
    }
}

impl std::fmt::Debug for Highlighting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Highlighting").finish_non_exhaustive()
    }
}

/// What the workers send back, taken at the poll: the tree's folders read again, a format's reads, the words found, a search's results.
#[derive(Default)]
pub(in crate::workbench) struct Inboxes {
    /// Files changed on disk read again for their tabs on a worker, back here.
    pub(in crate::workbench) reloads: kernel::work::Returns<Vec<tree::Reloaded>>,
    /// Files read again in the encoding the user chose, on a worker, back here.
    pub(in crate::workbench) format_reads: kernel::work::Returns<files::format::FormatRead>,
    /// A large document's selected word searched whole on a worker, back here.
    pub(in crate::workbench) words: kernel::work::Returns<occurrences::FoundWords>,
    /// A large document's find searched whole on a worker, back here.
    pub(in crate::workbench) found: kernel::work::Returns<find::search::Found>,
}

impl std::fmt::Debug for Inboxes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inboxes").finish_non_exhaustive()
    }
}
