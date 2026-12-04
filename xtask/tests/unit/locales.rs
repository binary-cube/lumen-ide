use super::*;

fn catalog(dir: &str, en: &[&str], ro: &[&str], built_in: bool) -> Catalog {
    let set = |k: &[&str]| k.iter().map(|k| (*k).to_owned()).collect();
    Catalog { dir: dir.into(), keys: BTreeMap::from([("en", set(en)), ("ro", set(ro))]), built_in }
}

#[test]
fn catalogs_agree_own_their_keys_and_are_built_in() {
    let fine = [
        catalog(CORE, &["app.a"], &["app.a"], true),
        catalog("m/locales", &["m.b"], &["m.b"], true),
    ];
    assert!(violations(&fine).is_empty());
    assert_eq!(all_keys(&fine).len(), 2);
    let one_language = [catalog("m/locales", &["m.b", "m.c"], &["m.b"], true)];
    assert_eq!(violations(&one_language).len(), 1);
    let twice =
        [catalog(CORE, &["m.b"], &["m.b"], true), catalog("m/locales", &["m.b"], &["m.b"], true)];
    assert_eq!(violations(&twice).len(), 1);
    let not_built = [catalog("m/locales", &["m.b"], &["m.b"], false)];
    assert_eq!(violations(&not_built).len(), 1);
}

/// The workspace's own catalogs: the core's, and the modules' found.
#[test]
fn the_workspace_s_catalogs_are_found() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let all = catalogs(&root);
    assert_eq!(all[0].dir, CORE);
    assert!(all.len() > 1, "the modules' catalogs");
}
