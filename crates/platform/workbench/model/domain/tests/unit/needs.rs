use super::*;
use crate::context::Target;
use crate::menus::MenuPlace;

fn on(target: Target) -> ActionContext {
    ActionContext::new(MenuPlace::TreeFile, vec![target])
}

fn file() -> Target {
    Target::new("/p/a.php".into(), false)
}

/// A row shown wherever its command runs, as before.
#[test]
fn any_is_met_anywhere() {
    assert!(Needs::ANY.met_by(&on(file())));
    assert!(Needs::ANY.met_by(&ActionContext::empty(MenuPlace::Editor)));
}

/// A kind among some: a file's row isn't a folder's, nor a view's.
#[test]
fn a_kind_is_met_by_that_kind_only() {
    let needs = Needs::kinds(&[kinds::FILE]);
    assert!(needs.met_by(&on(file())));
    assert!(!needs.met_by(&on(Target::new("/p/src".into(), true))));
    let view = Target::new("/p/dist.listing".into(), false).of_kind(kinds::VIEW);
    assert!(!needs.met_by(&on(view)), "a view's tab isn't a file");
    assert!(!needs.met_by(&ActionContext::empty(MenuPlace::Editor)), "nothing chosen");
    // A module's own kind, by its name.
    const TABLE: TargetKind = TargetKind("data.table");
    let row = Target::new("/db/users".into(), false).of_kind(TABLE);
    assert!(Needs::kinds(&[TABLE]).met_by(&on(row)));
}

/// Facts it must have, and must not.
#[test]
fn facts_are_all_had_and_none_of_the_others() {
    let mut tracked = file();
    tracked.facts.push("vcs.tracked");
    let needs = Needs::kinds(&[kinds::FILE]).facts(&["vcs.tracked"]).not(&["vcs.ignored"]);
    assert!(needs.met_by(&on(tracked.clone())));
    assert!(!needs.met_by(&on(file())), "not tracked");
    tracked.facts.push("vcs.ignored");
    assert!(!needs.met_by(&on(tracked)), "ignored");
}

/// A whole domain's action: only where the domain is the subject, or on the project's root;
/// never on a file, a folder or another domain's view.
#[test]
fn a_domains_action_is_met_only_where_it_is_the_subject() {
    let pull = Needs::global("vcs");
    assert!(!pull.met_by(&on(file())));
    assert!(!pull.met_by(&on(Target::new("/p/src".into(), true))));
    let listing = Target::new("/p/dist.listing".into(), false).of_kind(kinds::VIEW);
    assert!(!pull.met_by(&on(listing).about("listing")), "another domain's view");
    assert!(pull.met_by(&ActionContext::empty(MenuPlace::ToolStrip).about("vcs")));
    let root = Target::new("/p".into(), true).of_kind(kinds::ROOT);
    assert!(pull.met_by(&on(root)), "the project's root");
}

/// A row of one place only: the editor's file needs the editor, not the tree's same file.
#[test]
fn a_row_of_one_place_is_met_only_there() {
    let blame = Needs::kinds(&[kinds::FILE]).places(&[MenuPlace::Editor]);
    let in_editor = ActionContext::new(MenuPlace::Editor, vec![file()]);
    assert!(blame.met_by(&in_editor));
    let in_tree = ActionContext::new(MenuPlace::TreeFile, vec![file()]);
    assert!(!blame.met_by(&in_tree));
}

/// With several chosen: a row of one thing isn't shown; the others need every target to be of
/// their kinds and facts (the project's root among folders: no move), none with a fact they
/// refuse; the whole domain's rows need the root alone.
#[test]
fn several_chosen_are_all_asked() {
    let folder = |p: &str| Target::new(p.into(), true);
    let root = Target::new("/p".into(), true).of_kind(kinds::ROOT);
    let many = |targets| ActionContext::new(MenuPlace::TreeFolder, targets);
    let history = Needs::kinds(&[kinds::FILE]).one();
    assert!(history.met_by(&on(file())));
    assert!(!history.met_by(&many(vec![file(), file()])), "several: one thing only");
    let moved = Needs::kinds(&[kinds::FILE, kinds::FOLDER]);
    assert!(moved.met_by(&many(vec![folder("/p/a"), folder("/p/b")])));
    assert!(!moved.met_by(&many(vec![folder("/p/a"), root.clone()])), "the root among them");
    let mut untracked = file();
    untracked.facts.push("vcs.untracked");
    let tracked_files = Needs::kinds(&[kinds::FILE]).not(&["vcs.untracked"]);
    assert!(!tracked_files.met_by(&many(vec![file(), untracked])), "one of them new");
    let pull = Needs::global("vcs");
    assert!(!pull.met_by(&many(vec![root, folder("/p/a")])), "the root, not alone");
}
