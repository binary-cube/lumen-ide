//! The domain's rules: the biggest kept, the rest summed as one; where a measure is kept.

use super::*;

#[test]
fn the_biggest_are_kept_and_the_rest_summed() {
    let node = |size: u64| Node { name: size.to_string(), size, files: 1, ..Node::default() };
    let kept = kept(vec![node(1), node(5), node(3)], 2, false);
    assert_eq!(kept.iter().map(|n| n.size).collect::<Vec<_>>(), [5, 3, 1]);
    assert!(kept[2].other && kept[2].name == "1", "one more, summed");
    let a = report_file(Path::new("/s"), Path::new("/p/a"));
    assert_ne!(a, report_file(Path::new("/s"), Path::new("/p/b")));
    assert!(a.starts_with("/s/folder-sizes"));
}
