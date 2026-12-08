//! Marks around words (`**bold**`, `_italic_`, `~~struck~~`, `` `code` ``): put around the
//! selection (or the word under the cursor), taken away when they're there already.

use std::ops::Range;

use crate::Edit;

pub(crate) const BOLD: &str = "**";
pub(crate) const ITALIC: &str = "_";
pub(crate) const STRIKE: &str = "~~";
pub(crate) const CODE: &str = "`";

/// A fenced block's mark.
const FENCE: &str = "```";

/// A word's character (what a cursor inside a word takes).
fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '-'
}

/// The word around `at` (empty when `at` is between two non-words).
fn word_at(text: &str, at: usize) -> Range<usize> {
    let start = text[..at]
        .char_indices()
        .rev()
        .take_while(|(_, c)| word_char(*c))
        .last()
        .map_or(at, |(i, _)| i);
    let end =
        text[at..].char_indices().find(|(_, c)| !word_char(*c)).map_or(text.len(), |(i, _)| at + i);
    start..end
}

/// The selection without the spaces at its ends (marks hug the words).
fn trimmed(text: &str, selection: Range<usize>) -> Range<usize> {
    let inner = &text[selection.clone()];
    let start = selection.start + (inner.len() - inner.trim_start().len());
    let end = selection.end - (inner.len() - inner.trim_end().len());
    start..end.max(start)
}

/// `mark` toggled around `selection`.
pub(crate) fn toggle(text: &str, selection: Range<usize>, mark: &str) -> Option<Edit> {
    let n = mark.len();
    let mut selection = selection;
    if selection.is_empty() {
        let at = selection.start;
        // An empty pair around the cursor (`**|**`): taken away.
        if text[..at].ends_with(mark) && text[at..].starts_with(mark) {
            return Some(Edit {
                range: at - n..at + n,
                text: String::new(),
                select: at - n..at - n,
            });
        }
        selection = word_at(text, at);
        if selection.is_empty() {
            let pair = format!("{mark}{mark}");
            return Some(Edit { range: at..at, text: pair, select: at + n..at + n });
        }
    }
    if text[selection.clone()].contains('\n') {
        return Some(each_line(text, selection, mark));
    }
    let selection = trimmed(text, selection);
    let (s, e) = (selection.start, selection.end);
    // Marks just outside it: taken away.
    if s >= n && text[..s].ends_with(mark) && text[e..].starts_with(mark) {
        let inner = text[s..e].to_owned();
        return Some(Edit { range: s - n..e + n, select: s - n..e - n, text: inner });
    }
    // Marks inside it, at its ends: taken away.
    let inner = &text[s..e];
    if inner.len() >= 2 * n && inner.starts_with(mark) && inner.ends_with(mark) {
        let bare = inner[n..inner.len() - n].to_owned();
        let len = bare.len();
        return Some(Edit { range: s..e, text: bare, select: s..s + len });
    }
    let wrapped = format!("{mark}{inner}{mark}");
    Some(Edit { range: s..e, text: wrapped, select: s + n..e + n })
}

/// `mark` around each line of a selection over several lines (a mark can't span them).
fn each_line(text: &str, selection: Range<usize>, mark: &str) -> Edit {
    let block = &text[selection.clone()];
    let lines: Vec<String> = block
        .split('\n')
        .map(|line| {
            let body = line.trim();
            if body.is_empty() {
                return line.to_owned();
            }
            let lead = &line[..line.len() - line.trim_start().len()];
            format!("{lead}{mark}{body}{mark}")
        })
        .collect();
    let joined = lines.join("\n");
    let len = joined.len();
    Edit { range: selection.clone(), text: joined, select: selection.start..selection.start + len }
}

/// A code span on a selection within a line; a fenced block around several lines (or
/// taken away when the lines are fenced already).
pub(crate) fn code(text: &str, selection: Range<usize>) -> Option<Edit> {
    if !text[selection.clone()].contains('\n') {
        return toggle(text, selection, CODE);
    }
    let lines = crate::lines::line_range(text, selection);
    let (s, e) = (lines.start, lines.end);
    let before = s.checked_sub(1).map(|end| crate::lines::line_range(text, end..end));
    let after = (e < text.len()).then(|| crate::lines::line_range(text, e + 1..e + 1));
    let fenced = |r: &Option<Range<usize>>| {
        r.as_ref().is_some_and(|r| text[r.clone()].trim_start().starts_with(FENCE))
    };
    // The fence above opens a block (an even count of fences before it): the closing fence
    // of one block and the opening of the next never taken for a block around the lines.
    let opens = |r: &Range<usize>| {
        let above = text[..r.start].lines();
        above.filter(|l| l.trim_start().starts_with(FENCE)).count() % 2 == 0
    };
    if fenced(&before) && fenced(&after) && before.as_ref().is_some_and(opens) {
        let (Some(before), Some(after)) = (before, after) else { return None };
        let inner = text[s..e].to_owned();
        let len = inner.len();
        let end = (after.end + 1).min(text.len());
        let start = before.start;
        let keep_newline = after.end >= text.len();
        let text = if keep_newline { inner } else { format!("{inner}\n") };
        return Some(Edit { range: start..end, text, select: start..start + len });
    }
    let block = format!("{FENCE}\n{}\n{FENCE}", &text[s..e]);
    let len = block.len();
    Some(Edit { range: s..e, text: block, select: s + FENCE.len() + 1..s + len - FENCE.len() - 1 })
}

/// `mark` is open at `selection`'s start on its line: an odd count of them before it and
/// one after (bold's `**` counted whole, so italic's `_` isn't fooled by it).
pub(crate) fn within(text: &str, selection: Range<usize>, mark: &str) -> bool {
    let line = crate::lines::line_range(text, selection.start..selection.start);
    let before = &text[line.start..selection.start];
    let after = &text[selection.end.min(line.end)..line.end];
    let count = |s: &str| s.matches(mark).count();
    count(before) % 2 == 1 && count(after) > 0
}
