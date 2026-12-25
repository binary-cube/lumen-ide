use super::*;

#[test]
fn a_row_is_read_back_from_its_id() {
    for row in [
        RailRow::Show(3),
        RailRow::OwnWindow(4),
        RailRow::Close(5),
        RailRow::Join { project: 6, beside: 7 },
    ] {
        assert_eq!(RailRow::parse(&row.id()), Some(row));
    }
    for other in ["", "show", "show:", "show:x", "join:1", "join:1:", "open:1"] {
        assert_eq!(RailRow::parse(other), None, "{other}");
    }
}

#[test]
fn the_next_project_goes_around_the_ends() {
    let group = [10, 20, 30];
    assert_eq!(beside(&group, 10, true), Some(20));
    assert_eq!(beside(&group, 30, true), Some(10));
    assert_eq!(beside(&group, 10, false), Some(30));
    assert_eq!(beside(&[10], 10, true), None, "alone");
    assert_eq!(beside(&group, 40, true), None, "not there");
}
