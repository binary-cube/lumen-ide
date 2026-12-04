use super::*;

fn ready(deferred: &mut Deferred) -> Option<ViewerAction> {
    kernel::eventually::Wait::up_to(std::time::Duration::from_secs(2))
        .every(std::time::Duration::from_millis(2))
        .for_("it to end")
        .found(|| match deferred.poll() {
            Some(action) => Some(Some(action)),
            None => (!deferred.is_busy()).then_some(None),
        })
}

#[test]
fn the_action_comes_once_ready_and_the_last_start_wins() {
    let mut deferred = Deferred::default();
    assert_eq!(deferred.poll(), None);
    deferred.start("test", || Some(ViewerAction::OpenLink("first".into())));
    deferred.start("test", || Some(ViewerAction::OpenLink("second".into())));
    assert_eq!(ready(&mut deferred), Some(ViewerAction::OpenLink("second".into())));
    assert!(!deferred.is_busy());
    deferred.start("test", || None);
    assert_eq!(ready(&mut deferred), None);
}
