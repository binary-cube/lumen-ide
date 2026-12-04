use super::*;

/// It shows on its extensions, in any case, and on no other.
#[test]
fn it_shows_on_its_extensions_only() {
    let corner = FileCornerContribution {
        id: "sample",
        extensions: &["html", "htm"],
        icon: "eye",
        tooltip_key: "sample.tip",
        command: CommandId("sample.open"),
        menu: None,
        rows: None,
    };
    assert!(corner.shows_on("html") && corner.shows_on("HTM"));
    assert!(!corner.shows_on("md"));
    assert_eq!(corner.argument(&corner.row_id("x")), None, "no menu: no rows of its");
}
