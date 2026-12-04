use super::*;

#[test]
fn a_recording_s_file_is_known_by_its_name() {
    assert!(is_recording("profile-20261120-101500.json"));
    assert!(is_recording("profile-20261120-101500-2.json"));
    assert!(!is_recording("profile-2026-11-20.json"));
    assert!(!is_recording("profile-20261120-101500.json.tmp"));
    assert!(!is_recording("notes.json"));
}
