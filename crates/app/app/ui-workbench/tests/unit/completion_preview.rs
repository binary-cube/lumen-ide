use super::*;

#[test]
fn only_templates_with_text_are_previewed() {
    let item = |kind, insert: &str| CompletionItem {
        kind,
        insert: insert.to_owned(),
        ..CompletionItem::default()
    };
    assert!(previewed(&item(code_intelligence::CompletionKind::Snippet, "<p></p>")));
    assert!(!previewed(&item(code_intelligence::CompletionKind::Snippet, " ")));
    assert!(!previewed(&item(code_intelligence::CompletionKind::Tag, "<p></p>")));
}
