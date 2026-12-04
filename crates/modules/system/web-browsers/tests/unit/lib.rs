/// Every mark the domain may name is one the module brings, and each is a drawing.
#[test]
fn every_mark_named_is_brought() {
    let brought: Vec<&str> = crate::icons::MARKS.iter().map(|(name, _)| *name).collect();
    for (id, name) in [
        ("chrome", ""),
        ("firefox", ""),
        ("safari", ""),
        ("brave", ""),
        ("opera", ""),
        ("vivaldi", ""),
        ("arc", ""),
        ("duckduckgo", ""),
        ("tor", ""),
        ("zen", ""),
        ("librewolf", ""),
    ] {
        let mark = browsers::icons::icon_for(id, name).expect("a mark");
        assert!(brought.contains(&mark), "{mark} not brought");
    }
    assert!(crate::icons::MARKS.iter().all(|(_, svg)| svg.starts_with("<svg")));
}
