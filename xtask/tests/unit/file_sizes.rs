use super::*;

fn source(path: &str, lines: usize) -> Source {
    Source { path: path.into(), text: "x\n".repeat(lines) }
}

#[test]
fn long_files_are_refused_and_the_listed_ones_only_shrink() {
    let listed = read_listed("# before\nm/src/big.rs 1000\n");
    assert!(
        violations(&[source("m/src/big.rs", 1000), source("m/src/a.rs", 800)], &listed).is_empty()
    );
    assert_eq!(violations(&[source("m/src/big.rs", 1001)], &listed).len(), 1, "grew");
    assert_eq!(violations(&[source("m/src/big.rs", 700)], &listed).len(), 1, "split: off the list");
    // Shrunk but still long: the list follows it down; a new long file: refused.
    assert_eq!(
        violations(&[source("m/src/big.rs", 900), source("m/src/new.rs", 801)], &listed).len(),
        2
    );
    assert_eq!(violations(&[], &listed).len(), 1, "gone");
}

/// A module's `lib.rs` only wires it: past its limit, said; another file of a module, or a
/// crate's `lib.rs` elsewhere, by the general limit only.
#[test]
fn a_module_s_lib_only_wires_it() {
    let long = "x\n".repeat(MODULE_LIB_LIMIT + 1);
    let at = |path: &str| Source { path: path.into(), text: long.clone() };
    let found = violations(
        &[
            at("modules/tools/x/src/lib.rs"),
            at("modules/tools/x/src/view.rs"),
            at("modules/tools/x/infra/src/lib.rs"),
            at("modules/tools/x/infra/transport/src/lib.rs"),
            at("modules/tools/shared/common/src/lib.rs"),
            at("kernel/src/lib.rs"),
        ],
        &BTreeMap::new(),
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("modules/tools/x/src/lib.rs"));
}

/// A listed long file that shrank but stays long: the list is asked to follow it down (it
/// can't grow back to the old length unseen); the same length listed is fine.
#[test]
fn a_listed_file_that_shrank_is_listed_shorter() {
    let at = |n: usize| Source { path: "kernel/src/big.rs".into(), text: "x\n".repeat(n) };
    let listed: BTreeMap<String, usize> = [("kernel/src/big.rs".to_owned(), 900)].into();
    let found = violations(&[at(850)], &listed);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("write 850"));
    assert!(violations(&[at(900)], &listed).is_empty());
}
