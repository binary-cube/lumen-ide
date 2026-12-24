use super::*;

/// `format` on `text` where `[` `]` mark the selection (`|` a cursor): the text after it,
/// its new selection marked the same way.
fn run(format: Format, marked: &str) -> String {
    let (text, selection) = unmark(marked);
    let edit = format.apply(&text, selection).expect("an edit");
    mark(&edit.applied_to(&text), edit.select)
}

fn unmark(marked: &str) -> (String, Range<usize>) {
    if let Some(at) = marked.find('|') {
        return (marked.replacen('|', "", 1), at..at);
    }
    let start = marked.find('[').expect("a selection");
    let end = marked.find(']').expect("its end") - 1;
    (marked.replacen('[', "", 1).replacen(']', "", 1), start..end)
}

fn mark(text: &str, select: Range<usize>) -> String {
    if select.is_empty() {
        return format!("{}|{}", &text[..select.start], &text[select.start..]);
    }
    format!("{}[{}]{}", &text[..select.start], &text[select.clone()], &text[select.end..])
}

fn active(format: Format, marked: &str) -> bool {
    let (text, selection) = unmark(marked);
    format.active(&text, selection)
}

#[test]
fn bold_wraps_and_unwraps() {
    assert_eq!(run(Format::Bold, "a [word] b"), "a **[word]** b");
    assert_eq!(run(Format::Bold, "a **[word]** b"), "a [word] b");
    assert_eq!(run(Format::Bold, "a [**word**] b"), "a [word] b");
    assert_eq!(run(Format::Bold, "a [ word ] b"), "a  **[word]**  b", "spaces stay outside");
    assert_eq!(run(Format::Bold, "wo|rd"), "**[word]**", "the word under the cursor");
    assert_eq!(run(Format::Bold, "a | b"), "a **|** b");
    assert_eq!(run(Format::Bold, "a **|** b"), "a | b");
}

#[test]
fn italic_and_strike_toggle_too() {
    assert_eq!(run(Format::Italic, "[x]"), "_[x]_");
    assert_eq!(run(Format::Strike, "~~[x]~~"), "[x]");
    assert_eq!(run(Format::Bold, "[one\ntwo]"), "[**one**\n**two**]", "each line its own marks");
}

#[test]
fn code_is_a_span_or_a_block() {
    assert_eq!(run(Format::Code, "[x()]"), "`[x()]`");
    assert_eq!(run(Format::Code, "[a\nb]"), "```\n[a\nb]\n```");
    assert_eq!(run(Format::Code, "```\n[a\nb]\n```\nafter"), "[a\nb]\nafter");
    // Between two blocks (one's end, the next's start): wrapped, never the two joined.
    assert_eq!(
        run(Format::Code, "```\nx\n```\n[a\nb]\n```\ny\n```"),
        "```\nx\n```\n```\n[a\nb]\n```\n```\ny\n```"
    );
}

#[test]
fn line_marks_toggle_and_replace_each_other() {
    assert_eq!(run(Format::Bullets, "[a\nb]"), "[- a\n- b]");
    assert_eq!(run(Format::Bullets, "[- a\n- b]"), "[a\nb]");
    assert_eq!(run(Format::Numbers, "[- a\n\n- b]"), "[1. a\n\n2. b]");
    assert_eq!(run(Format::Tasks, "1. a|"), "- [ ] a|");
    assert_eq!(run(Format::Quote, "te|xt"), "> te|xt");
    assert_eq!(run(Format::Quote, "> te|xt"), "te|xt");
    assert_eq!(run(Format::Bullets, "|"), "- |", "an empty line starts a list");
}

#[test]
fn the_heading_goes_round() {
    assert_eq!(run(Format::Heading, "Ti|tle"), "# Ti|tle");
    assert_eq!(run(Format::Heading, "# Ti|tle"), "## Ti|tle");
    assert_eq!(run(Format::Heading, "### Ti|tle"), "Ti|tle");
}

#[test]
fn blocks_stand_on_lines_of_their_own() {
    assert_eq!(
        run(Format::Table, "text|"),
        "text\n\n| [Column] | Column |\n| --- | --- |\n|  |  |"
    );
    assert_eq!(run(Format::Link, "see [docs] now"), "see [docs]([https://]) now");
    assert_eq!(run(Format::Link, "|"), "[[link]](https://)");
    let (text, sel) = unmark("see [this]");
    let edit = link_to(&text, sel, LinkTo { label: "Page", target: "other.md" }).unwrap();
    assert_eq!(mark(&edit.applied_to(&text), edit.select), "see [[this]](other.md)");
    let (text, sel) = unmark("a|b");
    let edit = insert(&text, sel, ("![p](p.png)", true)).unwrap();
    assert_eq!(edit.applied_to(&text), "a\n![p](p.png)\nb");
}

#[test]
fn what_is_there_shows_pressed() {
    assert!(active(Format::Bold, "a **wo|rd** b"));
    assert!(!active(Format::Bold, "a wo|rd b"));
    assert!(active(Format::Italic, "_wo|rd_"));
    assert!(active(Format::Heading, "## Ti|tle"));
    assert!(active(Format::Bullets, "- it|em"));
    assert!(!active(Format::Numbers, "- it|em"));
    assert!(active(Format::Tasks, "- [x] do|ne"));
}

#[test]
fn a_selection_outside_the_text_does_nothing() {
    assert_eq!(Format::Bold.apply("ab", 1..9), None);
    assert_eq!(Format::Bold.apply("ș", 1..1), None, "inside a character");
}
