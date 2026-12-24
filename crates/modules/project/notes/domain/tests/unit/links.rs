use super::*;

const A: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const B: &str = "bbbbbbbb-0000-0000-0000-000000000002";

#[test]
fn a_link_is_relative_to_its_page() {
    let from = format!("{A}/pages/index.md");
    assert_eq!(
        relative(&from, &format!("{B}/pages/index.md")),
        format!("../../{B}/pages/index.md")
    );
    assert_eq!(relative(&from, &format!("{A}/pages/api notes.md")), "api%20notes.md");
    assert_eq!(
        relative(&from, &format!("{A}/attachments/a (1).png")),
        "../attachments/a%20%281%29.png"
    );
}

#[test]
fn a_link_resolves_back_and_never_leaves_the_folder() {
    let from = format!("{A}/pages/index.md");
    let to = format!("{B}/pages/my page.md");
    assert_eq!(resolve(&from, &relative(&from, &to)), Some(to));
    assert_eq!(resolve(&from, "../attachments/x.png#frag"), Some(format!("{A}/attachments/x.png")));
    for outside in ["../../../secret", "/etc/passwd", "https://example.com", "C:\\x", "#top", ""] {
        assert_eq!(resolve(&from, outside), None, "{outside}");
    }
}

#[test]
fn links_are_found_outside_code() {
    let text = "See [a](one.md \"title\") and ![pic](../attachments/p.png).\n\
                `[not](code.md)`\n\
                ```\n[nor](block.md)\n```\n\
                [angled](<two words.md>) [nested (x)](paren(1).md)\n";
    let found: Vec<(String, bool)> =
        links_in(text).into_iter().map(|f| (f.text, f.image)).collect();
    assert_eq!(
        found,
        vec![
            ("one.md".into(), false),
            ("../attachments/p.png".into(), true),
            ("two words.md".into(), false),
            ("paren(1).md".into(), false),
        ]
    );
    for f in links_in(text) {
        assert_eq!(&text[f.target.clone()], f.text);
    }
}

#[test]
fn a_page_renamed_is_retargeted_everywhere() {
    let from = format!("{A}/pages/index.md");
    let old = format!("{A}/pages/old.md");
    let new = format!("{A}/pages/new name.md");
    let text = "[x](old.md#part) [y](other.md) [z](./old.md)";
    let changed = retarget(text, &from, Moved { old: &old, new: &new }).unwrap();
    assert_eq!(changed, "[x](new%20name.md#part) [y](other.md) [z](new%20name.md)");
    assert_eq!(retarget("[y](other.md)", &from, Moved { old: &old, new: &new }), None);
}

#[test]
fn a_part_of_a_note_is_known_by_its_path() {
    let page = format!("{A}/pages/index.md");
    assert!(matches!(part_of(&page), Some((_, Part::Page(p))) if p == "index.md"));
    assert!(matches!(part_of(&format!("{A}/attachments/x.png")), Some((_, Part::Attachment(_)))));
    assert_eq!(part_of("notebook.toml"), None);
    assert_eq!(part_of(&format!("{A}/pages/sub/x.md")), None);
}

#[test]
fn a_label_is_escaped() {
    assert_eq!(markdown_link("a [b]", "x.md", false), "[a \\[b\\]](x.md)");
    assert_eq!(markdown_link("p", "p.png", true), "![p](p.png)");
}
