use super::*;

#[test]
fn a_button_is_found_where_it_was_drawn() {
    let mut row = ButtonRow::<u8> {
        drawn: vec![
            (Rect::new((0.0, 0.0), (10.0, 10.0)), 1),
            (Rect::new((12.0, 0.0), (10.0, 10.0)), 2),
        ],
        ..ButtonRow::default()
    };
    assert_eq!(row.at(Point::new(15.0, 5.0)), Some(2));
    assert_eq!(row.at(Point::new(11.0, 5.0)), None);
    assert!(row.hover(Some(Point::new(5.0, 5.0))));
    assert!(!row.hover(Some(Point::new(6.0, 5.0))), "the same button");
    let items = [Item { id: 2, icon: "bold", tip: "Bold".into(), group: 0 }];
    assert_eq!(row.tooltip_at(Point::new(15.0, 5.0), &items).map(|t| t.label), Some("Bold".into()));
    assert_eq!(row.rect_of(1).map(|r| r.min_x()), Some(0.0));
}
