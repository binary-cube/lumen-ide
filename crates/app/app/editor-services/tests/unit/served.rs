use super::*;

#[test]
fn an_empty_completion_is_kept_for_its_version_so_it_isnt_asked_every_frame() {
    let mut served = ServedRequests::default();
    let doc = DocumentId::next();
    served.completion = Some((doc, 4, Reply::ready(ServedCompletion::default())));
    served.completion_version = 7;
    served.completion_grace = Some(Instant::now() + SERVER_GRACE);
    assert!(served.deadline().is_some(), "its grace is waited for");
    let came = served.poll();
    assert!(came.changed && !came.links);
    assert!(served.completion_due, "the list made again at the next frame");
    let cache = served.completion_cache.as_ref().expect("kept");
    assert_eq!((cache.doc, cache.start, cache.retry), (doc, 4, Some(7)));
    assert_eq!(served.deadline(), None, "answered: nothing waited for");
}

#[test]
fn a_reply_that_went_leaves_no_question_waiting() {
    let mut served = ServedRequests::default();
    let doc = DocumentId::next();
    let (replier, reply) = Reply::pair();
    drop(replier);
    served.hover = Some((doc, 2, reply));
    served.hover_grace = Some(Instant::now() + SERVER_GRACE);
    assert!(served.hover_waiting());
    assert!(served.poll().changed);
    assert!(!served.hover_waiting());
    assert!(matches!(served.hover_answer, Some((d, 2, None)) if d == doc), "nothing to say");
}

#[test]
fn links_that_came_are_told_so_the_one_under_the_mouse_is_found_again() {
    let mut served = ServedRequests::default();
    let doc = DocumentId::next();
    served.links = Some((doc, 3, Reply::ready(Vec::new())));
    let came = served.poll();
    assert!(came.links && came.changed);
    assert!(served.links.is_none());
    assert!(matches!(&served.links_answer, Some((d, 3, l)) if *d == doc && l.is_empty()));
}

#[test]
fn a_question_still_waited_for_changes_nothing() {
    let mut served = ServedRequests::default();
    let (_replier, reply) = Reply::pair();
    served.signature = Some((DocumentId::next(), 0, reply));
    assert_eq!(served.poll(), Came::default());
    assert!(served.signature.is_some());
}
