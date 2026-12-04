use super::*;

/// What `reg query HKLM\SOFTWARE\Clients\StartMenuInternet /s` prints, with two browsers.
const LISTING: &str = "
HKEY_LOCAL_MACHINE\\SOFTWARE\\Clients\\StartMenuInternet\\WebOne
    (Default)    REG_SZ    Web One

HKEY_LOCAL_MACHINE\\SOFTWARE\\Clients\\StartMenuInternet\\WebOne\\Capabilities
    ApplicationName    REG_SZ    Web One

HKEY_LOCAL_MACHINE\\SOFTWARE\\Clients\\StartMenuInternet\\WebOne\\shell\\open\\command
    (Default)    REG_SZ    \"C:\\Program Files\\Web One\\one.exe\"

HKEY_LOCAL_MACHINE\\SOFTWARE\\Clients\\StartMenuInternet\\WEBTWO.EXE
    (Default)    REG_SZ    Web Two

HKEY_LOCAL_MACHINE\\SOFTWARE\\Clients\\StartMenuInternet\\WEBTWO.EXE\\shell\\open\\command
    (Default)    REG_SZ    C:\\Apps\\two.exe --single-argument %1

HKEY_LOCAL_MACHINE\\SOFTWARE\\Clients\\StartMenuInternet\\NoCommand
    (Default)    REG_SZ    Broken
";

/// The keys and their values as printed: the default value named "", a value's data with its
/// spaces.
#[test]
fn a_query_s_keys_are_read() {
    let keys = parse_query(LISTING);
    assert_eq!(keys.len(), 6);
    assert_eq!(keys[0].value(""), Some("Web One"));
    assert_eq!(keys[1].value("ApplicationName"), Some("Web One"));
    assert_eq!(keys[2].value(""), Some("\"C:\\Program Files\\Web One\\one.exe\""));
}

/// The browsers: each with its name and command; one without a command left out.
#[test]
fn the_registered_browsers_are_found() {
    let found = browsers(&parse_query(LISTING));
    let ids: Vec<&str> = found.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, ["WebOne", "WEBTWO.EXE"]);
    assert_eq!(found[1].name, "Web Two");
    assert_eq!(found[1].command, "C:\\Apps\\two.exe --single-argument %1");
}

/// The default: the browser whose program is the chosen program id's, whatever their
/// arguments and the case of the path.
#[test]
fn the_default_is_the_one_with_the_chosen_program() {
    let found = browsers(&parse_query(LISTING));
    let chosen = "\"c:\\apps\\TWO.exe\" --single-argument \"%1\"";
    assert_eq!(default_of(&found, chosen).map(|b| b.id.as_str()), Some("WEBTWO.EXE"));
    assert_eq!(default_of(&found, "C:\\Other\\other.exe %1"), None);
}

/// The default value in another language's parentheses is the default all the same.
#[test]
fn the_default_value_is_known_in_any_language() {
    let answer =
        "\nHKEY_CLASSES_ROOT\\X\\shell\\open\\command\n    (Implicit)    REG_SZ    x.exe %1\n";
    assert_eq!(parse_query(answer)[0].value(""), Some("x.exe %1"));
}

/// Variables are expanded, what isn't one is kept as written.
#[test]
fn variables_are_expanded() {
    let lookup =
        |name: &str| (name.eq_ignore_ascii_case("ProgramFiles")).then(|| "C:\\PF".to_owned());
    assert_eq!(expand("%ProgramFiles%\\x.exe %1", lookup), "C:\\PF\\x.exe %1");
    assert_eq!(expand("rate 50% of %Unknown%", lookup), "rate 50% of %Unknown%");
}
