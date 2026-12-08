use super::*;

#[test]
fn an_identity_is_written_and_read_back() {
    let id = NoteId::of(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
    let text = id.to_string();
    assert_eq!(text, "01234567-89ab-cdef-0123-456789abcdef");
    assert_eq!(NoteId::parse(&text), Some(id));
    assert_eq!(NoteId::parse(&text.to_uppercase()), Some(id));
    assert_eq!(NoteId::parse(&text.replace('-', "")), Some(id));
}

#[test]
fn what_isnt_an_identity_is_refused() {
    for bad in
        ["", "abc", "01234567-89ab-cdef-0123-456789abcdeg", "0123456789ab-cdef-0123-4567-89abcdef"]
    {
        assert_eq!(FolderId::parse(bad), None, "{bad}");
    }
}
