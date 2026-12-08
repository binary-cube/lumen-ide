use super::*;
use extensions::Checked;

const FILE: &str = r#"
[[template]]
id = "5b0c6f2e-6a0e-4b8e-9d0f-2f7a1e3c4d5b"
abbreviations = ["doc", "!"]
description = "HTML document"
languages = ["html", "php"]
context = "text"
body = '''
<html lang="${1:en}">
	$0
</html>'''

[[template]]
abbreviations = ["log"]
body = "console.log($0);"
"#;

#[test]
fn a_file_is_read_in_its_order() {
    let read = read(FILE).unwrap();
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].abbreviations, ["doc", "!"]);
    assert_eq!(read[0].languages, ["html", "php"]);
    assert_eq!(read[0].context.as_deref(), Some("text"));
    assert!(read[0].body.starts_with("<html lang=\"${1:en}\">\n\t$0"), "{:?}", read[0].body);
    assert!(read[1].in_language("css"), "no languages: every one");
    assert!(!read[0].in_language("css"));
    assert!(read.iter().all(|t| t.problem().is_none()));
}

#[test]
fn what_s_written_is_read_back_the_same() {
    let read = read(FILE).unwrap();
    let written = write(&read);
    assert_eq!(super::read(&written).unwrap(), read);
    assert!(written.contains("body = '''\n<html"), "a block of lines: {written}");
    // A body a block can't hold is quoted, and still comes back.
    let odd = TemplateData {
        abbreviations: vec!["q".into()],
        body: "it's '''here''' \u{7}'".into(),
        ..TemplateData::default()
    };
    assert_eq!(super::read(&write(std::slice::from_ref(&odd))).unwrap(), [odd]);
}

#[test]
fn a_broken_file_says_its_line() {
    let error = read("[[template]]\nabbreviations = [\"a\"\nbody = 1").unwrap_err();
    assert!(error.line >= 2, "{error}");
    assert!(read(&"#".repeat(MAX_FILE + 1)).is_err(), "too long");
}

#[test]
fn names_are_tidied_and_problems_found() {
    let read = read("[[template]]\nabbreviations = [\"a b\"]\ndescription = \"two\\nlines\\u202e\"\nbody = \"${1:x\"").unwrap();
    assert_eq!(read[0].description, "two lines");
    assert_eq!(read[0].problem(), Some(TemplateProblem::BadAbbreviation("a b".into())));
    let unclosed = TemplateData { abbreviations: vec!["a".into()], ..read[0].clone() };
    assert!(matches!(unclosed.problem(), Some(TemplateProblem::Body(_))));
    let none = TemplateData { abbreviations: Vec::new(), ..TemplateData::default() };
    assert_eq!(none.problem(), Some(TemplateProblem::NoAbbreviation));
    assert!(valid_abbreviation("link:css") && valid_abbreviation("!") && !valid_abbreviation(""));
    assert!(!valid_abbreviation(&"a".repeat(MAX_ABBREVIATION + 1)));
}

#[test]
fn a_pack_is_checked_whole() {
    assert_eq!(TemplatePack { module: "m", toml: FILE }.check(), Ok(()));
    let twice = "[[template]]\nabbreviations=[\"a\"]\nbody=\"\"\n[[template]]\nabbreviations=[\"a\"]\nbody=\"\"";
    let error = TemplatePack { module: "m", toml: twice }.check().unwrap_err();
    assert!(error.contains("twice"), "{error}");
    let broken =
        TemplatePack { module: "m", toml: "[[template]]\nabbreviations=[\"a\"]\nbody=\"${\"" };
    assert!(broken.check().is_err());
    assert!(broken.templates().is_empty(), "a broken one isn't used");
}

const PHP: Syntax = Syntax {
    line_comments: &["//", "#"],
    block_comment: Some(("/*", "*/")),
    quotes: "'\"",
    type_words: &["class", "interface", "trait", "enum"],
    code_tags: Some((&["<?php", "<?="], "?>")),
};

/// The brackets open where `|` is in `text`.
fn open_at(text: &str, syntax: &Syntax) -> Option<Vec<Open>> {
    let offset = text.find('|').unwrap();
    nesting(&text.replace('|', ""), offset, syntax)
}

#[test]
fn a_type_s_body_is_told_from_a_function_s() {
    let class = "<?php\nclass A extends B {\n    public function f() { $x = [1, 2]; }\n    |\n}";
    assert_eq!(open_at(class, &PHP), Some(vec![Open::TypeBody]));
    let method = "<?php\nclass A {\n    public function f() {\n        |\n    }\n}";
    assert_eq!(open_at(method, &PHP), Some(vec![Open::TypeBody, Open::Block]));
    let call = "<?php\nf($a, |";
    assert_eq!(open_at(call, &PHP), Some(vec![Open::Paren]));
    assert_eq!(open_at("<?php\n|", &PHP), Some(vec![]));
}

#[test]
fn comments_strings_and_text_outside_the_code_hold_no_place() {
    assert_eq!(open_at("<?php\n// a { comment |", &PHP), None);
    assert_eq!(open_at("<?php\n$s = 'a { |';", &PHP), None);
    assert_eq!(open_at("<?php\n/* { */ |", &PHP), Some(vec![]));
    assert_eq!(open_at("<p>{ |</p>", &PHP), None, "the page's text");
    assert_eq!(open_at("<?php if ($a) { ?><p>x</p><?php |", &PHP), Some(vec![Open::Block]));
    assert_eq!(open_at("<?php\n#[Attr]\nclass A { |", &PHP), Some(vec![Open::TypeBody]));
    let brace_in_string = "<?php\nclass A {\n    const X = '}';\n    |";
    assert_eq!(open_at(brace_in_string, &PHP), Some(vec![Open::TypeBody]));
}

#[test]
fn letters_of_any_script_before_the_cursor_are_stepped_over_whole() {
    let accented = "<?php\nclass Café {\n    private $preț = 'ă';\n    // ș, 日本\n    |";
    assert_eq!(open_at(accented, &PHP), Some(vec![Open::TypeBody]));
    assert_eq!(open_at("<?php\n$café = f(ă|", &PHP), Some(vec![Open::Paren]));
}

#[test]
fn a_language_s_places_are_checked() {
    const PLACES: &[TemplateContext] = &[
        TemplateContext { id: "class-body", name: "x" },
        TemplateContext { id: "class-body", name: "y" },
    ];
    let twice =
        TemplateLanguage { language: "php", sample: "a.php", contexts: PLACES, parents: &[] };
    assert!(twice.check().is_err());
    let own = TemplateLanguage {
        language: "ts",
        sample: "a.ts",
        contexts: &PLACES[..1],
        parents: &["ts"],
    };
    assert!(own.check().is_err());
    let fine = TemplateLanguage {
        language: "ts",
        sample: "a.ts",
        contexts: &PLACES[..1],
        parents: &["js"],
    };
    assert!(fine.check().is_ok());
    assert_eq!(fine.context("class-body").map(|c| c.name), Some("x"));
}
