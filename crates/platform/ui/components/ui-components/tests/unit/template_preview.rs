use super::*;

fn shown<'a>(text: &'a str, places: &'a Places) -> Shown<'a> {
    Shown { text, places, extension: "html", most_lines: 3, numbered: false }
}

#[test]
fn a_long_text_ends_in_dots() {
    let lines = lines(&shown("a\nbb\nc\nd\ne", &Places::default()));
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1], (2, "bb".to_owned()), "each line's start in the text");
    assert_eq!(lines[2].1, "…");
    assert_eq!(untabbed("\tx"), "    x");
}

#[test]
fn its_size_grows_with_its_lines_and_its_margin() {
    let none = Places::default();
    let shown = |text| shown(text, &none);
    let palette = Palette::dark();
    let mut text = TextSystem::new();
    let (w1, h1) = size(&mut text, (&palette, 1.0), &shown("<p>"));
    let (w2, h2) = size(&mut text, (&palette, 1.0), &shown("<p>\n<p>"));
    assert!(w1 > 0.0 && h2 > h1 && (w1 - w2).abs() < 0.5);
    let numbered = Shown { numbered: true, ..shown("<p>") };
    assert!(size(&mut text, (&palette, 1.0), &numbered).0 > w1);
}
