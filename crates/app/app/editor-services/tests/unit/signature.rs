use super::*;

/// A syntax reading each parameter as it's written.
#[derive(Debug)]
struct Plain;

impl SignatureSyntax for Plain {
    fn extensions(&self) -> &'static [&'static str] {
        &["x"]
    }

    fn parse(&self, text: &str) -> Param {
        Param { name: text.trim().to_owned(), ..Param::default() }
    }

    fn render(&self, param: &Param) -> String {
        param.name.clone()
    }
}

#[test]
fn the_parameter_list_after_the_declaration_is_read() {
    let text = "fn other() {}\nfn add(a, b) {}";
    let at = text.find("add").unwrap_or_default();
    let (inside, params) = declared_params(text, at, &Plain).expect("a list");
    assert_eq!(&text[inside], "a, b");
    let names: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn no_list_after_the_declaration_is_none() {
    assert!(declared_params("const A = 1;", 6, &Plain).is_none());
    assert!(declared_params("short", 99, &Plain).is_none(), "an offset past the text");
}
