use super::*;

fn x(abbreviation: &str) -> String {
    expand(abbreviation, "", "  ").unwrap()
}

#[test]
fn elements_classes_ids_attributes() {
    assert_eq!(x("div.class#bla"), r#"<div class="class" id="bla"></div>"#);
    assert_eq!(x(".card.big"), r#"<div class="card big"></div>"#);
    assert_eq!(x("a"), r#"<a href=""></a>"#);
    assert_eq!(x("img"), r#"<img src="" alt="">"#);
    assert_eq!(x("input:email[required]"), r#"<input type="email" required>"#);
    assert_eq!(x("btn:s{Trimite}"), r#"<button type="submit">Trimite</button>"#);
    assert_eq!(x("p{Salut}"), "<p>Salut</p>");
}

#[test]
fn nesting_siblings_multiplication() {
    assert_eq!(
        x("ul>li.item$*3"),
        "<ul>\n  <li class=\"item1\"></li>\n  <li class=\"item2\"></li>\n  <li class=\"item3\"></li>\n</ul>"
    );
    assert_eq!(x("ul>.x"), "<ul>\n  <li class=\"x\"></li>\n</ul>");
    assert_eq!(x("h1+p"), "<h1></h1>\n<p></p>");
    assert_eq!(x("div>p>span"), "<div>\n  <p><span></span></p>\n</div>");
    assert_eq!(x("table+"), "<table>\n  <tr>\n    <td></td>\n  </tr>\n</table>");
    assert!(expand("!", "", "  ").is_none(), "the document is a template's (`doc`, `!`)");
    assert!(x("p>lorem5").contains("Lorem ipsum dolor sit amet."));
    assert!(x("ul>li*2>a{Link $}").contains("Link 2"), "the child's `$` belongs to `li*2`");
}

#[test]
fn extraction_and_cursor() {
    let e = Emmet;
    let r = e.expand_line("    <p>div.a", "    ", "  ").unwrap();
    assert_eq!(r.replace, "div.a".len());
    assert_eq!(&r.text[..r.cursor], r#"<div class="a">"#);
    let r = e.expand_line("a[href]", "", "  ").unwrap();
    assert_eq!(&r.text[..r.cursor], "<a href=\"", "the cursor in the empty attribute");
    assert!(e.expand_line("hello", "", "  ").is_none(), "plain words don't expand");
    assert!(e.expand_line("<div class=\"x", "", "  ").is_none(), "not inside a tag");
    assert!(e.expand_line("Salut lume", "", "  ").is_none());
}

#[test]
fn tab_goes_through_every_empty_place() {
    let r = Emmet.expand_line("a[href]+img[src]", "", "  ").unwrap();
    let at: Vec<usize> = r.places.places.iter().map(|p| p.ranges[0].start).collect();
    assert_eq!(at[0], r.cursor, "the first is where the cursor is");
    let shown: Vec<&str> = at.iter().map(|i| &r.text[..*i]).collect();
    assert!(shown[1].ends_with("<a href=\"\">"), "then the link's text: {shown:?}");
    assert!(shown[2].ends_with("<img alt=\""), "then the image: {shown:?}");
    assert!(shown[3].ends_with("src=\""), "and its source: {shown:?}");
    assert!(
        Emmet.expand_line("div.a", "", "  ").unwrap().places.places.is_empty(),
        "one place: none to go"
    );
}

/// Abbreviations that would expand past what an editor can hold (a billion elements, a
/// text of gigabytes) aren't expanded; those within the limits still are.
#[test]
fn an_expansion_past_the_limits_is_refused() {
    assert!(expand("div*1000>div*1000>div*1000", "", "  ").is_none());
    assert!(expand("lorem999999999", "", "  ").is_none());
    assert!(expand("ul>li*100", "", "  ").is_some_and(|t| t.matches("<li>").count() == 100));
    assert!(expand("lorem5", "", "  ").is_some());
}

/// An element expands from its name with Tab, those holding raw text too: `script` and
/// `style` as their tag pair, a void one alone; one that is also a plain word (`var`,
/// `data`) only inside an abbreviation; text-level ones stay on their parent's line.
#[test]
fn every_element_expands_by_its_name() {
    assert_eq!(x("script"), "<script></script>");
    assert_eq!(x("style"), "<style></style>");
    assert_eq!(x("script:src"), r#"<script src=""></script>"#);
    assert_eq!(x("wbr"), "<wbr>");
    for tag in ["del", "ins", "kbd", "samp", "cite", "datalist", "ruby"] {
        assert_eq!(x(tag), format!("<{tag}></{tag}>"), "{tag}");
    }
    let e = Emmet;
    let r = e.expand_line("script", "", "  ").unwrap();
    assert_eq!(&r.text[..r.cursor], "<script>", "the cursor between its tags");
    for word in ["var", "data", "map", "menu", "search", "s", "q"] {
        assert!(
            e.expand_line(&format!("let {word}"), "", "  ").is_none(),
            "{word}: a plain word stays"
        );
    }
    assert_eq!(x("p>var"), "<p><var></var></p>");
    assert_eq!(x("p>kbd{Ctrl}"), "<p><kbd>Ctrl</kbd></p>", "on its parent's line");
}

/// Asked as the editor asks: the line, its indentation, the file's unit.
trait ExpandLine {
    fn expand_line(&self, line_before: &str, indent: &str, unit: &str) -> Option<Expansion>;
}

impl ExpandLine for Emmet {
    fn expand_line(&self, line_before: &str, indent: &str, unit: &str) -> Option<Expansion> {
        let at = ExpandAt { line_before, indent, unit, language: "html", ..ExpandAt::default() };
        Expander::expand(self, &at)
    }
}
