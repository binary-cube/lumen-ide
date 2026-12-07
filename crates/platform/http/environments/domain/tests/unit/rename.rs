//! A request renamed: where its name is written, the calls of its response following it,
//! the names refused.

use super::*;

fn label(text: &str, i: usize) -> String {
    crate::parse(text).requests[i].label()
}

const FILE: &str = "GET https://a.test\n\n### Second\n# @name login\nPOST https://b.test\n\n{\"#\": 1}\n\n###\nGET https://c.test/{{login.response.body.$.id}}\nAuthorization: Bearer {{ login.response.body.token }}\nX-Other: {{loginx.response.status}}\n";

/// Its `@name` when it has one, else its `###` title (one written when it has none); the
/// other requests, its body and the line ends as they were.
#[test]
fn a_request_is_renamed_where_its_name_is_written() {
    let bare = rename(FILE, 0, "First").unwrap();
    assert!(bare.starts_with("### First\nGET https://a.test\n"), "a separator written: {bare}");
    assert_eq!(crate::parse(&bare).requests.len(), 3);
    let titled = rename(FILE, 2, "Third").unwrap();
    assert!(titled.contains("### Third\nGET https://c.test"), "{titled}");
    assert_eq!((label(&titled, 2), label(&titled, 1)), ("Third".into(), "login".into()));
    assert_eq!(rename(FILE, 2, "a\nb").map(|t| label(&t, 2)), Ok("a b".into()));
    assert_eq!(rename(FILE, 0, "  "), Err(Unrenamed::Empty));
    assert_eq!(rename(FILE, 9, "x"), Err(Unrenamed::Missing));
    let crlf = FILE.replace('\n', "\r\n");
    let renamed = rename(&crlf, 1, "x").unwrap();
    assert!(renamed.contains("# @name x\r\nPOST"), "its line's end kept: {renamed:?}");
    let first = rename(&crlf, 0, "First").unwrap();
    assert!(first.starts_with("### First\r\nGET"), "the file's line end: {first:?}");
}

/// The calls of its response follow it (the other names alone); a name with spaces or
/// another request's is refused.
#[test]
fn the_calls_of_its_response_follow_it() {
    let named = rename(FILE, 1, "sign_in").unwrap();
    assert!(named.contains("### Second\n# @name sign_in\nPOST"), "the title kept: {named}");
    assert!(named.contains("{\"#\": 1}"), "its body as it was");
    assert!(named.contains("c.test/{{sign_in.response.body.$.id}}"), "{named}");
    assert!(named.contains("{{ sign_in.response.body.token }}"), "spaces kept: {named}");
    assert!(named.contains("{{loginx.response.status}}"), "another name alone");
    let chain = crate::chain::edges(&crate::parse(&named));
    assert_eq!(chain.iter().filter(|(from, to, _)| (*from, *to) == (1, 2)).count(), 2);
    assert_eq!(rename(FILE, 1, "sign in"), Err(Unrenamed::Spaced));
    assert_eq!(rename(FILE, 2, "login"), Err(Unrenamed::Taken));
    assert!(rename(FILE, 0, "two words").is_ok(), "nobody calls it");
}

/// Its `@name` is the one the parser reads: the last, written `@name value`; `@name=x` or an
/// empty `@name` isn't one (its title is its name then).
#[test]
fn the_name_renamed_is_the_one_the_parser_reads() {
    let text = "### login\n# @name=x\n# @name\nPOST https://a.test\n\nGET https://b.test/{{login.response.status}}\n";
    assert_eq!(label(text, 0), "login");
    let renamed = rename(text, 0, "auth").unwrap();
    assert!(renamed.starts_with("### auth\n# @name=x\n# @name\n"), "{renamed}");
    assert!(renamed.contains("{{auth.response.status}}"));
    let two = "# @name first\n# @name second\nGET https://a.test\n";
    let renamed = rename(two, 0, "third").unwrap();
    assert_eq!(renamed, "# @name first\n# @name third\nGET https://a.test\n");
    assert_eq!(label(&renamed, 0), "third");
}
