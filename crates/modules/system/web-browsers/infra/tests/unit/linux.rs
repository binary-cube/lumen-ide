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

/// A browser's own icon: the one its entry names, the best size in any data folder; none
/// there, none.
#[test]
fn a_browser_s_icon_is_the_one_its_entry_names() {
    let scratch = kernel::Scratch::new("browsers-linux-icons");
    let (user, system) = (scratch.path().join("user"), scratch.path().join("system"));
    let write = |path: PathBuf, bytes: &[u8]| {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder made");
        std::fs::write(path, bytes).expect("written");
    };
    let png = |side: u32, color: [u8; 4]| {
        let pixels = color.repeat((side * side) as usize);
        image_decode::encode_png(side, side, pixels).expect("a picture")
    };
    let named = |icon: &str| format!("{}Icon={icon}\n", entry("One", true));
    write(system.join("applications/one.desktop"), named("one").as_bytes());
    write(system.join("applications/two.desktop"), named("two").as_bytes());
    write(system.join("applications/three.desktop"), named("three").as_bytes());
    write(user.join("icons/hicolor/48x48/apps/one.png"), &png(48, [255, 0, 0, 255]));
    write(system.join("icons/hicolor/128x128/apps/one.png"), &png(128, [0, 0, 255, 255]));
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#00ff00"/></svg>"##;
    write(system.join("icons/hicolor/scalable/apps/two.svg"), svg.as_bytes());
    let finder = DesktopFinder { data: vec![user, system], config: Vec::new() };
    let found = browsers::ordered(finder.installed());
    let of = |id: &str| finder.picture(found.iter().find(|b| b.id == id).expect("found"));
    let one = of("one.desktop").expect("its icon");
    assert_eq!((one.side, &one.rgba[..4]), (128, &[0, 0, 255, 255][..]), "the best size");
    let two = of("two.desktop").expect("a drawing");
    assert_eq!((two.side, &two.rgba[..4]), (128, &[0, 255, 0, 255][..]), "drawn large");
    assert!(of("three.desktop").is_none());
}
