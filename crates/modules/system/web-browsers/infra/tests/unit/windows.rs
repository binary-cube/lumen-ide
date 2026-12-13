use super::*;

/// A registry answering from a table of (the query's first word, its printed answer).
struct Table(Vec<(&'static str, String)>);

impl Registry for Table {
    fn query(&self, args: &[&str]) -> Option<String> {
        let first = args.first()?;
        self.0.iter().find(|(key, _)| key.eq_ignore_ascii_case(first)).map(|(_, a)| a.clone())
    }
}

/// The browsers of the machine and the user, the default the one whose program the https
/// link's chosen program id opens with.
#[test]
fn the_registered_browsers_and_the_default_are_found() {
    let machine = "\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Clients\\StartMenuInternet\\One\n    (Default)    REG_SZ    Web One\n\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Clients\\StartMenuInternet\\One\\shell\\open\\command\n    (Default)    REG_SZ    \"C:\\One\\one.exe\"\n".to_owned();
    let user = "\nHKEY_CURRENT_USER\\SOFTWARE\\Clients\\StartMenuInternet\\Two\n    (Default)    REG_SZ    Web Two\n\nHKEY_CURRENT_USER\\SOFTWARE\\Clients\\StartMenuInternet\\Two\\shell\\open\\command\n    (Default)    REG_SZ    C:\\Users\\u\\Two\\two.exe %1\n".to_owned();
    let choice = format!(
        "\n{}\n    ProgId    REG_SZ    TwoHTML\n",
        USER_CHOICE.replace("HKCU", "HKEY_CURRENT_USER")
    );
    let command = "\nHKEY_CLASSES_ROOT\\TwoHTML\\shell\\open\\command\n    (Default)    REG_SZ    \"C:\\Users\\u\\Two\\two.exe\" --page \"%1\"\n".to_owned();
    let finder = RegistryFinder::new(Table(vec![
        (ROOTS[0], machine),
        (ROOTS[1], user),
        (USER_CHOICE, choice),
        ("HKCR\\TwoHTML\\shell\\open\\command", command),
    ]));
    let found = browsers::ordered(finder.installed());
    let shown: Vec<(&str, bool)> = found.iter().map(|b| (b.name.as_str(), b.default)).collect();
    assert_eq!(shown, [("Web Two", true), ("Web One", false)]);
}

/// A registry with nothing: no browsers, no failure.
#[test]
fn an_empty_registry_finds_none() {
    assert!(RegistryFinder::new(Table(Vec::new())).installed().is_empty());
}

/// Looked at by hand: the icons of the programs in `PROGRAMS` (`:` between them), written to
/// `ICONS_TO`.
#[test]
#[ignore = "reads programs given: PROGRAMS=… ICONS_TO=… cargo test -p browsers-system programs_icons -- --ignored --nocapture"]
fn programs_icons() {
    let programs = std::env::var("PROGRAMS").unwrap_or_default();
    for path in programs.split(':').map(std::path::Path::new) {
        let icon = icon_of(path);
        println!("{}: {:?}", path.display(), icon.as_ref().map(|p| p.side));
        if let (Some(dir), Some(p)) = (std::env::var_os("ICONS_TO"), icon) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let file = std::path::Path::new(&dir).join(format!("{name}-{}.rgba", p.side));
            std::fs::write(file, p.rgba).expect("written");
        }
    }
}
