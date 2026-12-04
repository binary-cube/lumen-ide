use super::*;

/// Estimates at first, real counts for the lines around a view (only those read), the line at
/// the top kept in place when one above it changes; the rest counted only when asked.
#[test]
fn rows_are_estimated_then_settled_where_shown() {
    let mut rows = WrappedRows::default();
    // Every other line long: 1 row or 3 estimated (its real count here: 4).
    let lengths: Vec<usize> = (0..40).map(|i| if i % 2 == 1 { 250 } else { 10 }).collect();
    rows.fill(lengths.iter().map(|&l| estimate(l, 100)));
    assert_eq!(rows.total(), 20 + 20 * 3);
    assert!(!rows.exact(1) && rows.exact(0));
    // A view 4 rows tall, its top at line 20's first row.
    let top = rows.first(20);
    let mut read = Vec::new();
    let moved = rows.anchor((top, 4), |line| {
        read.push(line);
        4
    });
    assert!(!read.is_empty() && read.iter().all(|&l| (17..30).contains(&l)), "{read:?}");
    assert_eq!(rows.at(rows.first(20)), (20, 0));
    assert_eq!(moved, i64::from(rows.first(20)) - i64::from(top), "the top line kept");
    assert!(!rows.exact(1), "far above: still estimated");
    assert!(rows.settle(0..40, |_| 4), "the rest grew from 3 to 4");
    assert!(!rows.any_estimated());
    assert!(!rows.settle(0..40, |_| unreachable!("all known")), "nothing read again");
    assert_eq!(rows.total(), 20 + 20 * 4);
    rows.set(4, 2);
    assert_eq!(rows.rows(4), 2);
}
