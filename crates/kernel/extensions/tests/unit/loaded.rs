use super::*;

#[test]
fn a_kind_kept_is_listed_in_its_order_and_others_are_empty() {
    let mut loaded = Loaded::default();
    loaded.keep(vec!["one", "two"]);
    assert_eq!(loaded.all::<&str>(), ["one", "two"]);
    assert!(loaded.all::<u32>().is_empty(), "a kind nobody contributed");
    loaded.keep(vec!["three"]);
    assert_eq!(loaded.all::<&str>(), ["three"], "kept again: replaced");
}

#[test]
fn what_the_app_leaves_is_listed_by_type_with_its_own_added() {
    let mut contributions = Contributions::default();
    contributions
        .items
        .entry(TypeId::of::<&str>())
        .or_default()
        .push((ModuleId::new_static("one"), Box::new("from one")));
    let mut loaded = Loaded::from(contributions);
    loaded.add(ModuleId::new_static("app"), "the app's");
    assert_eq!(loaded.all::<&str>(), ["from one", "the app's"]);
}
