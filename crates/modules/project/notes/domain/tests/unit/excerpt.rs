use super::*;

#[test]
fn the_marks_go_the_words_stay() {
    let md = "# Plan\n\n> **Important**: see [the doc](../x.md) and ![a pic](p.png)\n\n- [ ] first *task*\n1. second `step`\n\n```rust\nfn hidden() {}\n```\n| a | b |\n|---|---|\n| c | d |\n<br/>after\n";
    assert_eq!(
        excerpt(md, 200),
        "Plan Important: see the doc and a pic first task second step a b c d after"
    );
}

#[test]
fn an_excerpt_is_cut() {
    let md = "word ".repeat(100);
    let cut = excerpt(&md, 20);
    assert!(cut.chars().count() <= 20, "{cut}");
    assert_eq!(excerpt("", 20), "");
}
