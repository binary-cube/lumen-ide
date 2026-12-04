//! The browsers' marks the module brings (`icons/`, see its README): contributed to the app's
//! icons at start, named as `browsers::icons` finds them.

/// Each mark's name and its drawing.
pub(crate) const MARKS: [(&str, &str); 11] = [
    ("browser-chrome", include_str!("../icons/browser-chrome.svg")),
    ("browser-firefox", include_str!("../icons/browser-firefox.svg")),
    ("browser-safari", include_str!("../icons/browser-safari.svg")),
    ("browser-brave", include_str!("../icons/browser-brave.svg")),
    ("browser-opera", include_str!("../icons/browser-opera.svg")),
    ("browser-vivaldi", include_str!("../icons/browser-vivaldi.svg")),
    ("browser-arc", include_str!("../icons/browser-arc.svg")),
    ("browser-duckduckgo", include_str!("../icons/browser-duckduckgo.svg")),
    ("browser-tor", include_str!("../icons/browser-tor.svg")),
    ("browser-zen", include_str!("../icons/browser-zen.svg")),
    ("browser-librewolf", include_str!("../icons/browser-librewolf.svg")),
];
