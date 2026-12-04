use super::*;

fn hint_key(doc: DocumentId, version: u64) -> HintKey {
    (doc, version, 0, MARGIN, false)
}

#[test]
fn a_scroll_asks_at_once_and_a_typed_change_after_its_pause() {
    let mut jobs = InsightJobs::default();
    let doc = DocumentId::next();
    assert!(jobs.hints_start(hint_key(doc, 1), false), "scrolled: at once");
    let typed = hint_key(doc, 2);
    assert!(!jobs.hints_start(typed, true), "typed: not before the pause");
    assert!(!jobs.hints_start(typed, true), "asked again in the pause: still waiting");
    let at = jobs.deadline(Some(doc)).expect("the pause's end");
    assert!(at > Instant::now() && at <= Instant::now() + HINTS_DELAY);
    assert!(!jobs.idle(), "a pause is waited for");
}

#[test]
fn a_pause_is_due_only_for_the_document_in_front() {
    let mut jobs = InsightJobs::default();
    let (shown, other) = (DocumentId::next(), DocumentId::next());
    let key: LensKey = (other, 2, 0, 0, false);
    assert!(!jobs.lenses_start(key, true));
    assert_eq!(jobs.deadline(Some(shown)), None, "another tab's pause asks for no frame");
    assert!(jobs.deadline(Some(other)).is_some());
}

#[test]
fn a_pause_ended_starts_the_ask_once() {
    let mut jobs = InsightJobs::default();
    let doc = DocumentId::next();
    let key = hint_key(doc, 2);
    jobs.hints_due = Some((key, Instant::now()));
    assert!(jobs.hints_start(key, true), "its pause over: started");
    assert!(jobs.deadline(Some(doc)).is_none(), "its pause is over");
    assert!(jobs.idle());
}

#[test]
fn an_offset_follows_the_edits_and_is_lost_inside_a_replaced_zone() {
    let at = kernel::TextPosition::default();
    let changes = [document::TextChange {
        start: 2,
        old_end: 5,
        new_end: 3,
        start_point: at,
        old_end_point: at,
        new_end_point: at,
    }];
    assert_eq!(moved(&changes, 10), Some(8), "after: moved back by what went");
    assert_eq!(moved(&changes, 1), Some(1), "before: untouched");
    assert_eq!(moved(&changes, 4), None, "inside: gone");
}
