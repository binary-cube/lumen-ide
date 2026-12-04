use super::*;
use workspace::Mark;

#[test]
fn an_entry_s_mark_becomes_its_fact_and_providers_add_theirs() {
    let absent = Target::new("/p/a.php".into(), false).with_mark(Mark::None, true);
    let changed = Target::new("/p/b.php".into(), false).with_mark(Mark::Changed, false);
    let fine = Target::new("/p/c".into(), true).with_mark(Mark::None, false);
    assert!(absent.has(facts::ABSENT) && changed.has(facts::CHANGED) && fine.facts.is_empty());
    let mut ctx = ActionContext::new(MenuPlace::TreeFile, vec![absent, changed, fine]);
    assert_eq!(ctx.path(), Some(Path::new("/p/a.php")));
    assert!(ctx.any(facts::ABSENT) && !ctx.all(facts::ABSENT));
    // A provider's fact, once per target; an unknown path is ignored.
    ctx.add(Path::new("/p/c"), "remote.excluded");
    ctx.add(Path::new("/p/c"), "remote.excluded");
    ctx.add(Path::new("/elsewhere"), "remote.excluded");
    assert_eq!(ctx.targets[2].facts, ["remote.excluded"]);
    assert!(!ActionContext::empty(MenuPlace::Editor).all(facts::ABSENT));
}

/// Its folder: the first target when the tree says it's one; a file isn't.
#[test]
fn a_context_s_folder_is_only_a_folder() {
    let dir = ActionContext::new(MenuPlace::TreeFolder, vec![Target::new("src".into(), true)]);
    assert_eq!(dir.folder(), Some(Path::new("src")));
    let file = ActionContext::new(MenuPlace::Editor, vec![Target::new("a.php".into(), false)]);
    assert_eq!(file.folder(), None);
    assert_eq!(ActionContext::empty(MenuPlace::Editor).folder(), None);
}

/// A module's view in a tab, or a module's own thing (a commit at its repository's path), is no
/// entry of the disk: nothing takes its path for a file or a folder to act on.
#[test]
fn only_the_disks_entries_have_paths() {
    let view = Target::new("/p/dist.view-sample".into(), false).of_kind(kinds::VIEW);
    let commit = Target::thing(TargetKind("vcs.commit"), "/repo".into(), "0123".into());
    for target in [view, commit] {
        let context = ActionContext::new(MenuPlace::View, vec![target]);
        assert_eq!((context.path(), context.file(), context.folder()), (None, None, None));
        assert!(context.paths().is_empty());
    }
    let root = Target::new("/p".into(), true).of_kind(kinds::ROOT);
    let context = ActionContext::new(MenuPlace::TreeFolder, vec![root]);
    assert_eq!(context.folder(), Some(std::path::Path::new("/p")));
}
