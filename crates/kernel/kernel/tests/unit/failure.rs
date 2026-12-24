use super::*;

#[test]
fn a_disk_error_keeps_its_kind_and_what_it_said() {
    let error = std::io::Error::new(std::io::ErrorKind::NotFound, "no such file");
    let failure = Failure::from(error);
    assert_eq!(failure.kind, FailureKind::Missing);
    assert_eq!(failure.detail, "no such file");
    let denied = Failure::from(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    assert_eq!(denied.kind, FailureKind::Denied);
}

#[test]
fn built_fluently_and_shown_for_the_log() {
    let failure = Failure::new(FailureKind::Invalid).detail("a name with a /");
    assert_eq!(failure.to_string(), "a name with a /");
    assert_eq!(Failure::new(FailureKind::Busy).to_string(), "Busy");
}
