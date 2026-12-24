use super::*;
use command_model::Requires;

fn workbench() -> Workbench {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb
}

/// A scratch folder with a file (a Git repository of its own when `git`).
fn folder(name: &str, git: bool) -> (PathBuf, kernel::Scratch) {
    let held = kernel::Scratch::new(&format!("menu-states-{name}"));
    let dir = held.to_path_buf();
    std::fs::write(dir.join("a.php"), "<?php\necho 1;\n").unwrap();
    if git {
        let ok = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&dir)
            .status()
            .is_ok_and(|s| s.success());
        assert!(ok, "git init in a scratch folder");
    }
    (crate::workbench::canonical(&dir), held)
}

/// The project opened, and its repository looked for (in the background).
fn open(wb: &mut Workbench, dir: &std::path::Path) {
    wb.open_project(dir).unwrap();
    kernel::eventually::surely(
        "the repository to be looked for",
        std::time::Duration::from_secs(20),
        || {
            if wb.repository_known() {
                return true;
            }
            wb.poll_decorations();
            false
        },
    );
}

fn state(wb: &Workbench, id: &str) -> RowState {
    wb.row_state(&wb.menu_context(), id)
}

/// The contributed commands and tool windows needing `need`, by their rows' ids (whichever
/// modules contributed them: none is named).
fn needing(wb: &Workbench, need: Requires) -> Vec<String> {
    let commands = wb.support.commands.iter().filter(|c| c.handler.requires().contains(&need));
    let mut ids: Vec<String> = commands.map(|c| c.spec.id.0.to_owned()).collect();
    let tools = wb.support.tools.iter().filter(|t| t.requires().contains(&need));
    ids.extend(tools.map(|t| format!("{}{}", crate::commands::TOOL_WINDOW_PREFIX, t.id())));
    ids
}

/// A contributed command needing a language other than `language` (none: no such command).
fn of_another_language(wb: &Workbench, language: &str) -> Option<String> {
    let other = |r: &Requires| matches!(r, Requires::Language(l) if *l != language);
    let command = wb.support.commands.iter().find(|c| c.handler.requires().iter().any(other));
    command.map(|c| c.spec.id.0.to_owned())
}

#[test]
fn with_nothing_open_the_project_and_file_rows_are_greyed_out_with_why() {
    let wb = workbench();
    let context = wb.menu_context();
    // Nothing open; the window itself can be kept on top (a test's window says so).
    let bare = command_model::MenuContext { keeps_on_top: true, ..Default::default() };
    assert_eq!(context, bare);
    // What needs a repository (rows, windows), for want of a project first.
    let repository = needing(&wb, Requires::Repository);
    for id in &repository {
        assert_eq!(state(&wb, id), RowState::Disabled(Some(Requires::Project)), "{id}");
    }
    assert_eq!(state(&wb, "project.search"), RowState::Disabled(Some(Requires::Project)));
    assert_eq!(state(&wb, "file.save"), RowState::Disabled(Some(Requires::Tab)));
    assert_eq!(state(&wb, "code.comment"), RowState::Disabled(Some(Requires::TextFile)));
    assert_eq!(state(&wb, "tab.reopen_closed"), RowState::Disabled(Some(Requires::ClosedTab)));
    assert_eq!(state(&wb, "navigate.back"), RowState::Disabled(Some(Requires::BackHistory)));
    // What needs nothing stays.
    for id in ["file.new", "project.open", "app.settings", "view.zoom_in", "edit.copy"] {
        assert_eq!(state(&wb, id), RowState::Enabled, "{id}");
    }
    // The menus' rows greyed out: those needing a repository among them, the always-there
    // ones not.
    let disabled = wb.disabled_rows(&context);
    let in_menus = |id: &String| disabled.iter().any(|(d, _)| d == id);
    assert!(repository.is_empty() || repository.iter().any(in_menus));
    assert!(!disabled.iter().any(|(id, _)| id == "file.new"));
    // Their keys do nothing either.
    assert!(!wb.command_applies(crate::commands::SAVE));
    assert!(wb.command_applies(crate::commands::NEW_FILE));
}

#[test]
fn a_project_without_a_repository_greys_out_what_needs_one_and_a_file_brings_the_editors_rows() {
    let (dir, _dir_held) = folder("plain", false);
    let mut wb = workbench();
    open(&mut wb, &dir);
    let context = wb.menu_context();
    assert!(context.project && !context.repository && context.tabs == 0);
    for id in needing(&wb, Requires::Repository) {
        assert_eq!(state(&wb, &id), RowState::Disabled(Some(Requires::Repository)), "{id}");
    }
    assert_eq!(state(&wb, "project.search"), RowState::Enabled);
    assert_eq!(state(&wb, "file.save"), RowState::Disabled(Some(Requires::Tab)));
    wb.open_file(&dir.join("a.php")).unwrap();
    let context = wb.menu_context();
    assert!(context.text_file && context.file_on_disk && context.tabs == 1);
    assert_eq!(context.language.as_deref(), Some("php"));
    for id in ["file.save", "code.comment", "code.fold", "navigate.line", "file.reveal_in_project"]
    {
        assert_eq!(state(&wb, id), RowState::Enabled, "{id}");
    }
    // One tab: no other to go to; another language's rows not for PHP.
    assert_eq!(state(&wb, "tab.next"), RowState::Disabled(Some(Requires::OtherTabs)));
    if let Some(id) = of_another_language(&wb, "php") {
        assert!(matches!(state(&wb, &id), RowState::Disabled(_)), "{id}");
    }
    kernel::scratch::remove_all(&dir);
}

#[test]
fn in_a_repository_with_a_file_what_needs_one_applies() {
    let (dir, _dir_held) = folder("git", true);
    let mut wb = workbench();
    open(&mut wb, &dir);
    wb.open_file(&dir.join("a.php")).unwrap();
    let context = wb.menu_context();
    assert!(context.project && context.repository);
    // What needs no more than a repository and a file (its own state aside: a conflict to
    // show, a change to revert) isn't greyed out for want of them.
    for id in needing(&wb, Requires::Repository) {
        let state = state(&wb, &id);
        assert!(!matches!(state, RowState::Disabled(Some(_))), "{id}: {state:?}");
    }
    kernel::scratch::remove_all(&dir);
}

/// File › Close Project: greyed out (its keys doing nothing) without a project, there with
/// one, in File beside Open Project.
#[test]
fn close_project_needs_a_project() {
    use crate::commands as cmd;
    let mut wb = workbench();
    assert_eq!(state(&wb, "project.close"), RowState::Disabled(Some(Requires::Project)));
    assert!(!wb.command_applies(cmd::CLOSE_PROJECT));
    let (dir, _dir_held) = folder("close-project", false);
    open(&mut wb, &dir);
    assert_eq!(state(&wb, "project.close"), RowState::Enabled);
    assert!(wb.command_applies(cmd::CLOSE_PROJECT));
    assert_eq!(cmd::menu_path(cmd::CLOSE_PROJECT), cmd::menu_path(cmd::OPEN_PROJECT));
    assert!(!cmd::menu_path(cmd::CLOSE_PROJECT).is_empty());
    kernel::scratch::remove_all(&dir);
}

/// The contributed submenus' rows for `place`, by their ids.
fn submenu_rows(wb: &Workbench, place: workbench_model::MenuPlace) -> Vec<String> {
    let mut ids = Vec::new();
    for entry in wb.contributed_menus(place) {
        if let ui_workbench::MenuEntry::Submenu { entries, .. } = entry {
            for row in entries {
                if let ui_workbench::MenuEntry::Item { id, .. } = row {
                    ids.push(id);
                }
            }
        }
    }
    ids
}

/// The contributed menus' rows whose needs match `wanted`, by their ids (whichever modules
/// contributed them: none is named).
fn rows_needing(wb: &Workbench, wanted: impl Fn(&workbench_model::Needs) -> bool) -> Vec<String> {
    let rows = wb.support.menus.iter().flat_map(|m| m.rows.iter());
    let needing = rows.filter_map(|row| match row {
        workbench_model::MenuRow::Needs(id, needs) if wanted(needs) => Some(id.0.to_owned()),
        _ => None,
    });
    needing.collect()
}

/// Plan 108: what a menu acts on has a kind (a file, the project's root, a module's view in a
/// tab), found without the disk; the rows asking for a file go with a file and never with a
/// view's tab, a whole domain's rows with the root and never a file.
#[test]
fn what_was_chosen_decides_the_rows_it_gets() {
    use workbench_model::{MenuPlace, kinds};
    let (dir, _dir_held) = folder("kinds", true);
    let mut wb = workbench();
    open(&mut wb, &dir);
    let for_files = rows_needing(&wb, |n| n.kinds.contains(&kinds::FILE));
    let whole_domain = rows_needing(&wb, |n| n.global.is_some());
    let any_of = |rows: &[String], among: &[String]| rows.iter().any(|r| among.contains(r));
    let kind = |wb: &Workbench| wb.action_context().targets.first().map(|t| t.kind);
    wb.set_menu_target(Some(dir.join("a.php")));
    assert_eq!(kind(&wb), Some(kinds::FILE));
    let file = submenu_rows(&wb, MenuPlace::TreeFile);
    assert!(for_files.is_empty() || any_of(&file, &for_files), "{file:?}");
    assert!(!any_of(&file, &whole_domain), "{file:?}");
    wb.set_menu_target(Some(dir.clone()));
    assert_eq!(kind(&wb), Some(kinds::ROOT));
    let root = submenu_rows(&wb, MenuPlace::TreeFolder);
    assert!(whole_domain.is_empty() || any_of(&root, &whole_domain), "{root:?}");
    wb.set_menu_target(Some(dir.join("dist.view-sample")));
    assert_eq!(kind(&wb), Some(kinds::VIEW));
    let view = submenu_rows(&wb, MenuPlace::TreeFile);
    assert!(!any_of(&view, &for_files), "{view:?}");
    wb.clear_menu_target();
    kernel::scratch::remove_all(&dir);
}

/// The submenus' labels among `entries`.
fn submenu_labels(entries: &[ui_workbench::MenuEntry]) -> Vec<String> {
    let labels = entries.iter().filter_map(|e| match e {
        ui_workbench::MenuEntry::Submenu { label, .. } => Some(label.clone()),
        _ => None,
    });
    labels.collect()
}

/// Plan 108e: a view's menu opened on a file gets the modules' menus for that file after its
/// own rows, the menu's context that file; a view about a domain gets them without that
/// domain's own menu (its rows already are the view's). No module named: the domain is
/// whichever menu came first.
#[test]
fn a_views_menu_on_a_file_gets_the_modules_menus_for_it() {
    let (dir, _dir_held) = folder("view-target", true);
    let mut wb = workbench();
    open(&mut wb, &dir);
    let own = vec![ui_workbench::MenuEntry::Separator];
    let file = workbench_model::Target::new(dir.join("a.php"), false);
    let entries = wb.with_target_menus(own.clone(), (vec![file.clone()], None));
    let labels = submenu_labels(&entries);
    assert!(!labels.is_empty(), "the modules' menus for a file");
    assert_eq!(wb.action_context().path(), Some(dir.join("a.php").as_path()));
    // Its own rows alone when it says nothing of what it was opened on.
    wb.clear_menu_target();
    assert_eq!(wb.with_target_menus(vec![], (Vec::new(), None)).len(), 0);
    // In a view about the first menu's domain: that menu left out, the others kept.
    let first = wb.support.menus.iter().find(|m| i18n::t(m.label_key) == labels[0]);
    let domain = first.expect("the menu shown").id;
    let in_domain = wb.with_target_menus(own, (vec![file], Some(domain)));
    let without = submenu_labels(&in_domain);
    assert!(!without.contains(&labels[0]), "{without:?}");
    assert_eq!(without.len(), labels.len() - 1, "the others stay");
    kernel::scratch::remove_all(&dir);
}

/// A view about a domain, for the tab test: it says the domain, draws nothing.
struct About(&'static str);

impl ui_workbench::Viewer for About {
    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}

    fn menu_domain(&self) -> Option<&'static str> {
        Some(self.0)
    }
}

/// A view's tab, the view about a domain: its menu has that domain's own actions (what its
/// menu offers behind its own button); a view about none, nothing of the kind. The domain is
/// whichever contributed menu has such actions: none is named.
#[test]
fn a_views_tab_gets_its_domains_own_actions() {
    let (dir, _dir_held) = folder("view-domain", true);
    let mut wb = workbench();
    open(&mut wb, &dir);
    let about = wb.support.menus.iter().find_map(|m| wb.domain_menu(m.id).map(|_| m));
    let Some(menu) = about.map(|m| (m.id, i18n::t(m.label_key))) else { return };
    let (domain, label) = menu;
    let tab_of = |wb: &mut Workbench, viewer: Box<dyn ui_workbench::Viewer>| {
        let mut doc = document::Document::new("");
        doc.mark_saved(dir.join("about.view-sample"));
        let fonts = (wb.look.code_font.clone(), None);
        let mut tab = super::super::Tab::new((doc, languages::LanguageId::PLAIN_TEXT), fonts);
        let kind = ("sample", ui_workbench::ViewerKind::Replace);
        tab.viewer =
            Some(super::super::TabViewer::new(viewer, kind, super::super::ViewMode::Preview));
        wb.push_tab(tab);
        wb.active
    };
    let tab = tab_of(&mut wb, Box::new(About(domain)));
    let labels = submenu_labels(&wb.tab_menu(tab, "Finder"));
    assert!(labels.contains(&label), "{labels:?}");
    kernel::scratch::remove_all(&dir);
}

/// A choice among commands is a submenu of its rows, never switches: the ones in force (their
/// handlers' `switched`) checked, the others not. No module named: every menu holding a
/// choice is looked at.
#[test]
fn a_choice_is_a_submenu_with_the_one_in_force_checked() {
    let mut wb = workbench();
    let menus = Arc::clone(&wb.support);
    let mut seen = 0;
    for menu in &menus.menus {
        let choices: Vec<_> = menu
            .rows
            .iter()
            .filter_map(|row| match row {
                workbench_model::MenuRow::Choices(choices) => Some(*choices),
                _ => None,
            })
            .collect();
        if choices.is_empty() {
            continue;
        }
        let entries = wb.tool_menu_entries(menu.id).expect("its menu");
        for choice in choices {
            let label = i18n::t(choice.label_key);
            let Some(ui_workbench::MenuEntry::Submenu { entries: rows, .. }) = entries.iter().find(
                |e| matches!(e, ui_workbench::MenuEntry::Submenu { label: l, .. } if *l == label),
            ) else {
                panic!("{label}: a submenu");
            };
            assert_eq!(rows.len(), choice.rows.len(), "{label}: every choice");
            for (row, (id, key)) in rows.iter().zip(choice.rows) {
                let ui_workbench::MenuEntry::Item { id: row_id, label, on, look, .. } = row else {
                    panic!("{label}: a row");
                };
                assert_eq!((row_id.as_str(), label.clone()), (id.0, i18n::t(key)));
                assert_eq!(*on, None, "{row_id}: no switch");
                assert_eq!(look.checked, wb.command_switched(*id) == Some(true), "{row_id}");
            }
            seen += 1;
        }
    }
    assert!(seen > 0, "some module offers a choice");
}
