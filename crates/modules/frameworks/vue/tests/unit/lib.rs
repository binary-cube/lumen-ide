use super::*;

#[test]
fn directives_in_tags() {
    let src = "<li v-f";
    assert_eq!(
        code_intelligence::attribute_name_at(src, src.len(), &['-', ':']).map(|r| &src[r]),
        Some("v-f")
    );
    assert!(code_intelligence::attribute_name_at("<li>v-f", 7, &['-', ':']).is_none());
    assert!(API.iter().all(|(_, sig)| sig.starts_with('(')));
}

/// Its components are the files `.gitignore` doesn't leave out: changed (at the root, in a
/// folder), they're gathered again.
#[test]
fn a_gitignore_changed_gathers_the_components_again() {
    for file in [".gitignore", "assets/.gitignore"] {
        assert!(code_intelligence::watched(WATCHES, file), "{file}");
    }
    assert!(!code_intelligence::watched(WATCHES, "src/Kernel.php"));
}
