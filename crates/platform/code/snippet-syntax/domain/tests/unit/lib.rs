use super::*;

/// Variables from a table.
struct Values(&'static [(&'static str, &'static str)]);

impl Variables for Values {
    fn value(&self, name: &str) -> Option<String> {
        self.0.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned())
    }
}

/// A place's one range (as `ranges` lists it).
fn one(range: std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
    vec![range]
}

fn out(body: &str) -> Rendered {
    render(&parse(body).unwrap(), &(), Indent::default())
}

fn kind(body: &str) -> ErrorKind {
    parse(body).unwrap_err().kind
}

#[test]
fn places_go_by_number_and_zero_is_the_end() {
    let r = out("a($2, $1)$0;");
    assert_eq!(r.text, "a(, );");
    let numbers: Vec<u32> = r.stops.iter().map(|s| s.number).collect();
    assert_eq!(numbers, [1, 2]);
    assert_eq!(r.stops[0].ranges, one(4..4));
    assert_eq!(r.stops[1].ranges, one(2..2));
    assert_eq!(r.end, Some(5));
    assert_eq!(r.first_cursor(), 4, "the first place");
    let plain = out("no places");
    assert_eq!((plain.end, plain.first_cursor()), (None, 9), "the end, without places");
}

#[test]
fn a_place_s_text_is_written_and_chosen() {
    let r = out("<html lang=\"${1:en}\">${2:title}");
    assert_eq!(r.text, "<html lang=\"en\">title");
    assert_eq!(r.stops[0].ranges, one(12..14));
    assert_eq!(&r.text[r.stops[1].ranges[0].clone()], "title");
}

#[test]
fn the_same_place_twice_is_written_once_in_both() {
    let r = out("<${1:div}>$0</$1>");
    assert_eq!(r.text, "<div></div>");
    assert_eq!(r.stops[0].ranges, [1..4, 7..10]);
    // Its text given by whichever occurrence has one.
    assert_eq!(out("$1 = ${1:x}").text, "x = x");
}

#[test]
fn places_hold_places() {
    let r = out("${1:new ${2:Thing}()}");
    assert_eq!(r.text, "new Thing()");
    assert_eq!(r.stops[0].ranges, one(0..11));
    assert_eq!(r.stops[1].ranges, one(4..9));
    // A place inside its own text isn't written again.
    assert_eq!(out("${1:a$1}").text, "a");
}

#[test]
fn a_choice_writes_its_first_and_offers_all() {
    let r = out("method=\"${1|GET,POST,a\\,b|}\"");
    assert_eq!(r.text, "method=\"GET\"");
    assert_eq!(r.stops[0].choices, ["GET", "POST", "a,b"]);
    assert_eq!(kind("${1||}"), ErrorKind::BadChoice);
    assert_eq!(kind("${1|a,b"), ErrorKind::Unclosed);
}

#[test]
fn variables_take_their_values_or_their_defaults() {
    let body = parse("$FILE_BASE ${YEAR} ${NOPE:none} $UNKNOWN!").unwrap();
    assert_eq!(body.variables(), ["FILE_BASE", "YEAR", "NOPE", "UNKNOWN"]);
    let values = Values(&[("FILE_BASE", "index"), ("YEAR", "2026")]);
    assert_eq!(render(&body, &values, Indent::default()).text, "index 2026 none !");
    // A default holding a place: the place is there.
    let r = render(&parse("${NAME:${1:x}}").unwrap(), &(), Indent::default());
    assert_eq!((r.text.as_str(), r.stops[0].ranges.clone()), ("x", one(0..1)));
}

#[test]
fn transforms_are_passed_over() {
    assert_eq!(out("${TM_FILENAME/(.*)\\.(\\w+)/${1:/upcase}/g}x").text, "x");
    assert_eq!(out("${1:a} ${1/(.*)/$1/}").text, "a a");
    assert_eq!(kind("${NAME/open"), ErrorKind::Unclosed);
}

#[test]
fn escapes_and_lone_dollars_are_text() {
    assert_eq!(out("\\$1 \\} \\\\ \\n").text, "$1 } \\ \\n");
    assert_eq!(out("costs $ 5, ${1:a\\}b}").text, "costs $ 5, a}b");
    assert_eq!(out("end$").text, "end$");
}

#[test]
fn new_lines_are_indented_as_their_line_and_tabs_become_its_unit() {
    let body = parse("<body>\n\t$0\n</body>").unwrap();
    let r = render(&body, &(), Indent { line: "  ", unit: "    " });
    assert_eq!(r.text, "<body>\n      \n  </body>");
    assert_eq!(r.end, Some("<body>\n      ".len()));
    // A tab after the line's start stays a tab.
    let r = render(&parse("a\tb").unwrap(), &(), Indent { line: "", unit: "  " });
    assert_eq!(r.text, "a\tb");
}

#[test]
fn malformed_bodies_say_what_and_where() {
    assert_eq!(parse("ok ${1:open").unwrap_err(), SyntaxError { at: 3, kind: ErrorKind::Unclosed });
    assert_eq!(kind("${}"), ErrorKind::Malformed);
    assert_eq!(kind("${1x}"), ErrorKind::Malformed);
    assert_eq!(kind("${NAME"), ErrorKind::Malformed);
    assert_eq!(kind("${NAME:x"), ErrorKind::Unclosed);
    assert_eq!(kind("$99999"), ErrorKind::BadNumber);
    // A `}` escaped at the end doesn't close it.
    assert_eq!(kind("${1:a\\}"), ErrorKind::Unclosed);
}

#[test]
fn hostile_bodies_are_bounded() {
    assert_eq!(kind(&"a".repeat(MAX_BODY + 1)), ErrorKind::TooLong);
    let deep = "${1:".repeat(MAX_DEPTH + 1) + &"}".repeat(MAX_DEPTH + 1);
    assert_eq!(kind(&deep), ErrorKind::TooDeep);
    let many: String = (1..=MAX_PLACES as u32 + 1).map(|n| format!("${n}")).collect();
    assert_eq!(kind(&many), ErrorKind::TooMany);
    // A huge value is cut, never past the limit, on a character's edge.
    struct Huge;
    impl Variables for Huge {
        fn value(&self, _: &str) -> Option<String> {
            Some("é".repeat(MAX_RENDERED))
        }
    }
    let r = render(&parse("$SELECTION").unwrap(), &Huge, Indent::default());
    assert!(r.text.len() <= MAX_RENDERED && r.text.is_char_boundary(r.text.len()));
}

#[test]
fn cursor_names_the_end() {
    let r = out("a$CURSOR b ${CURSOR}");
    assert_eq!((r.text.as_str(), r.end), ("a b ", Some(1)), "the first is the end");
    assert!(parse("$CURSOR").unwrap().variables().is_empty());
}

#[test]
fn the_places_listed_end_with_zero() {
    let body = parse("$2 $0 ${1:a} $2 ${3|x|}").unwrap();
    assert_eq!(body.places(), [1, 2, 3, 0]);
}

#[test]
fn text_beyond_ascii_keeps_its_places_on_character_edges() {
    let r = out("ă${1:ș}î$0");
    assert_eq!(r.text, "ășî");
    assert_eq!(&r.text[r.stops[0].ranges[0].clone()], "ș");
    assert!(r.text.is_char_boundary(r.end.unwrap()));
}

#[test]
fn where_each_piece_is_written() {
    let text = "a $1 ${2:x $NAME} ${3|p,q|} \\$4";
    let found: Vec<(&str, Option<u32>)> =
        spans(text).iter().map(|s| (&text[s.range.clone()], s.number)).collect();
    assert_eq!(
        found,
        [("$1", Some(1)), ("${2:x $NAME}", Some(2)), ("$NAME", None), ("${3|p,q|}", Some(3))]
    );
    assert_eq!(spans("ok $1 ${2:broken").len(), 1, "what's read before the fault");
}

/// A body past the limit, a character of several bytes across it: read up to the character
/// before, never cut inside one.
#[test]
fn a_long_body_is_cut_between_characters() {
    let text = format!("{}é $1", "a".repeat(MAX_BODY - 1));
    assert!(!text.is_char_boundary(MAX_BODY), "the limit falls inside `é`");
    assert!(spans(&text).is_empty(), "read up to the limit");
}
