use super::*;
use crate::editing::entries;

const MINE: &str = r#"
[[template]]
id = "a1"
abbreviations = ["log"]
languages = ["php"]
body = "error_log($0);"

[[template]]
id = "a2"
abbreviations = ["dump"]
languages = ["php"]
body = "var_dump($0);"
"#;

const THEIRS: &str = r#"
[[template]]
id = "b1"
abbreviations = ["log"]
languages = ["php"]
body = "logger()->info($0);"

[[template]]
id = "a2"
abbreviations = ["each"]
languages = ["php"]
body = "foreach ($1 as $2) {$0}"

[[template]]
abbreviations = ["log"]
languages = ["css"]
body = "/* $0 */"

[[template]]
abbreviations = []
body = "broken"
"#;

/// A place of one file, `php.toml`, holding `text`.
fn place_of(text: &str) -> (Vec<(String, String)>, Vec<Entry>) {
    let files = vec![("php.toml".to_owned(), text.to_owned())];
    let (listed, _) = entries(Scope::Global, &files);
    (files, listed)
}

/// New ids, numbered.
fn ids() -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        n += 1;
        format!("new-{n}")
    }
}

/// What `changed` wrote in `file`, read again.
fn read_back(changed: &[(String, Option<String>)], file: &str) -> Vec<TemplateData> {
    let text = changed.iter().find(|(f, _)| f == file).and_then(|(_, t)| t.clone());
    text.map(|t| templates::read(&t).unwrap()).unwrap_or_default()
}

#[test]
fn the_chosen_templates_are_written_as_one_file_read_back_the_same() {
    let (_, listed) = place_of(MINE);
    let text = exported(listed.iter().map(|e| &e.data));
    let back = templates::read(&text).unwrap();
    assert_eq!(back, listed.iter().map(|e| e.data.clone()).collect::<Vec<_>>());
}

#[test]
fn a_file_brought_in_says_which_clash_and_leaves_the_broken_out() {
    let (files, listed) = place_of(MINE);
    let place = Place { scope: Scope::Global, files: &files, unreadable: &[], listed: &listed };
    let incoming = incoming(THEIRS, place).unwrap();
    assert_eq!(incoming.templates.len(), 3);
    assert_eq!(incoming.left_out, 1, "the one without an abbreviation");
    assert_eq!(incoming.clashing, [0], "php's log; css's log shares no language");
    assert!(super::incoming("[[template", place).is_err(), "not the format");
}

#[test]
fn a_clash_kept_adds_only_the_others() {
    let (files, listed) = place_of(MINE);
    let place = Place { scope: Scope::Global, files: &files, unreadable: &[], listed: &listed };
    let incoming = incoming(THEIRS, place).unwrap();
    let changed = imported(place, (incoming, Clash::Keep), &mut ids());
    let php = read_back(&changed, "php.toml");
    let names: Vec<&str> = php.iter().map(|t| t.abbreviations[0].as_str()).collect();
    assert_eq!(names, ["log", "dump", "each"]);
    assert_eq!(php[0].body, "error_log($0);", "mine kept");
    assert_eq!(php[2].id.as_deref(), Some("new-1"), "an id in use is made anew");
    assert_eq!(read_back(&changed, "css.toml").len(), 1, "in its language's file");
}

#[test]
fn a_clash_replaced_takes_the_old_one_out() {
    let (files, listed) = place_of(MINE);
    let place = Place { scope: Scope::Global, files: &files, unreadable: &[], listed: &listed };
    let incoming = incoming(THEIRS, place).unwrap();
    let changed = imported(place, (incoming, Clash::Replace), &mut ids());
    let php = read_back(&changed, "php.toml");
    let bodies: Vec<&str> = php.iter().map(|t| t.body.as_str()).collect();
    assert_eq!(bodies, ["var_dump($0);", "logger()->info($0);", "foreach ($1 as $2) {$0}"]);
    assert_eq!(php[1].id.as_deref(), Some("b1"), "its own id kept");
}

#[test]
fn both_kept_numbers_the_new_one() {
    let (files, listed) = place_of(MINE);
    let place = Place { scope: Scope::Global, files: &files, unreadable: &[], listed: &listed };
    let incoming = incoming(THEIRS, place).unwrap();
    let changed = imported(place, (incoming, Clash::Both), &mut ids());
    let php = read_back(&changed, "php.toml");
    let names: Vec<&str> = php.iter().map(|t| t.abbreviations[0].as_str()).collect();
    assert_eq!(names, ["log", "dump", "log2", "each"]);
}

#[test]
fn a_file_that_can_t_be_read_is_never_written_over() {
    let files = vec![("php.toml".to_owned(), "[[template".to_owned())];
    let place = Place { scope: Scope::Global, files: &files, unreadable: &[], listed: &[] };
    let incoming = incoming(THEIRS, place).unwrap();
    let changed = imported(place, (incoming, Clash::Keep), &mut ids());
    assert!(changed.iter().all(|(f, _)| f != "php.toml"), "{changed:?}");
    assert_eq!(read_back(&changed, "php-2.toml").len(), 2);
}

#[test]
fn a_file_the_store_couldn_t_read_is_never_written_over() {
    let unreadable = ["php.toml".to_owned()];
    let place = Place { scope: Scope::Global, files: &[], unreadable: &unreadable, listed: &[] };
    let incoming = incoming(THEIRS, place).unwrap();
    let changed = imported(place, (incoming, Clash::Keep), &mut ids());
    assert!(changed.iter().all(|(f, _)| f != "php.toml"), "{changed:?}");
}
