use super::*;

/// A desktop entry for a program opening web links (or not, with `web` false).
fn entry(name: &str, web: bool) -> String {
    let mime = if web { "text/html;x-scheme-handler/https;" } else { "text/plain;" };
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec=/opt/{name} %u\nMimeType={mime}\n"
    )
}

/// The browsers among the entries, the user's hiding the system's of the same id, one in a
/// vendor's folder named with its folder, the default from the user's mimeapps.list.
#[test]
fn the_browsers_and_the_default_are_found() {
    let scratch = kernel::Scratch::new("browsers-linux");
    let (user, system, config) =
        (scratch.path().join("user"), scratch.path().join("system"), scratch.path().join("config"));
    let write = |path: PathBuf, text: &str| {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder made");
        std::fs::write(path, text).expect("written");
    };
    write(system.join("applications/web-one.desktop"), &entry("System One", true));
    write(user.join("applications/web-one.desktop"), &entry("User One", true));
    write(system.join("applications/editor.desktop"), &entry("Editor", false));
    write(system.join("applications/vendor/two.desktop"), &entry("Two", true));
    write(
        config.join("mimeapps.list"),
        "[Default Applications]\nx-scheme-handler/https=vendor-two.desktop\n",
    );
    let finder = DesktopFinder { data: vec![user, system], config: vec![config] };
    let found = browsers::ordered(finder.installed());
    let shown: Vec<(&str, &str, bool)> =
        found.iter().map(|b| (b.id.as_str(), b.name.as_str(), b.default)).collect();
    assert_eq!(
        shown,
        [("vendor-two.desktop", "Two", true), ("web-one.desktop", "User One", false)]
    );
    assert_eq!(found[1].program, Program::Command("/opt/User One %u".into()));
    assert_ne!(finder.stamp(), 0);
}
