//! The sources' window: asking before changes are lost, a password's move said, the
//! folders made from the list's menu, its buttons' tooltips, its lists, the drag, the
//! scrollbars and the wheel, the keys, the filter, the password never copied.

use std::sync::Arc;
use ui_components::{ModalView, Pointing, Selecting, TextEditing};

use database::Scope;

use super::*;
use crate::sources::tests::{project, source};
use crate::sources::{Plan, SecretOp, move_notes};

#[test]
fn the_modal_asks_before_changes_are_lost() {
    let p = project("modal");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    assert!(view.editor().is_some(), "the lists were read");
    assert!(view.may_close(), "nothing to lose: closed");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.editor_mut().unwrap().add("server");
    assert!(!view.may_close(), "asked first");
    assert!(view.asks_to_discard());
    assert_eq!(view.take_action(), None);
    view.discard();
    assert_eq!(view.take_action(), Some(ui_components::ViewerAction::Close));
    assert!(p.sessions.catalog().all().is_empty(), "nothing applied");
    // Applied: nothing to ask any more.
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.editor_mut().unwrap().add("server");
    assert!(view.apply());
    assert!(view.may_close());
    kernel::scratch::remove_all(&p.dir);
}

#[test]
fn a_password_move_is_said() {
    let mut from = source("db");
    from.secrets = SecretPolicy::ProjectVault;
    let mut to = from.clone();
    to.scope = Scope::Global;
    let plan = Plan { secrets: vec![SecretOp::Move { from, to }], ..Plan::default() };
    let notes = move_notes(&plan);
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("shop"));
}

#[test]
fn folders_made_from_the_lists_menu_reach_the_catalog_on_apply() {
    let p = project("folders");
    let mut shop = source("db");
    shop.name = "shop".into();
    p.sessions.catalog().add(shop.clone()).unwrap();
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    assert!(view.command("ds:top-folder:project"), "New Folder");
    assert_eq!(view.focus(), Some(&Field::FolderName), "its name to type");
    view.type_text("prod");
    let folder = view.editor().unwrap().selected_folder.unwrap();
    assert!(view.command(&format!("ds:folder-color:{folder}:red")));
    assert!(view.command(&format!("ds:source-move:{}:{folder}", shop.id)));
    let editor = view.editor().unwrap();
    let at = editor.entries.iter().position(|e| e.source.id == shop.id).unwrap();
    assert_eq!(editor.color_of(at), Some(database::SourceColor::Red));
    assert!(p.sessions.catalog().folders().is_empty(), "nothing before Apply");
    assert!(view.apply());
    let catalog = p.sessions.catalog();
    assert_eq!(catalog.folders().len(), 1);
    assert_eq!(catalog.folders()[0].name, "prod", "typed over the new name");
    assert_eq!(catalog.get(shop.id).unwrap().folder, Some(folder));
    assert_eq!(catalog.color_of(shop.id), Some(database::SourceColor::Red));
    // Taken away from the menu: the source stays, at the top.
    assert!(view.command(&format!("ds:folder-delete:{folder}")));
    assert!(view.apply());
    assert!(catalog.folders().is_empty());
    assert_eq!(catalog.get(shop.id).unwrap().folder, None);
    p.manual.run_all();
    kernel::scratch::remove_all(&p.dir);
}

/// The modal drawn once (its parts' places and tooltips known).
fn paint_modal(view: &mut SourcesView) {
    use ui_components::Viewer as _;
    let mut text = text_layout::TextSystem::new();
    let mut scene = render_api::Scene::default();
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    view.paint(ui_components::ViewerPaint {
        bounds: kernel::Rect::new((0.0, 0.0), (1100.0, 760.0)),
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
}

#[test]
fn every_icon_button_of_the_modal_has_a_tooltip() {
    use crate::sources::form::Tab;
    use crate::views::sources::Hit;
    let p = project("tips");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.editor_mut().unwrap().add("server");
    paint_modal(&mut view);
    let icon_only = |hit: &Hit| {
        matches!(
            hit,
            Hit::Tool(_)
                | Hit::SourceColor(Some(_))
                | Hit::FolderColor(Some(_))
                | Hit::Reveal
                | Hit::RemoveOption(_)
        )
    };
    let check = |view: &SourcesView| {
        let mut count = 0;
        for (r, hit) in view.hits.iter().filter(|(_, h)| icon_only(h)) {
            let at =
                kernel::Point::new(r.min_x() + r.size.width / 2.0, r.min_y() + r.size.height / 2.0);
            let tip = view.tooltip_at(at).unwrap_or_else(|| panic!("no tooltip on {hit:?}"));
            assert!(!tip.label.trim().is_empty(), "{hit:?}");
            count += 1;
        }
        count
    };
    // The tools (all five, a source selected), the named colors, the password's eye.
    let general = check(&view);
    assert_eq!(general, 5 + database::SourceColor::NAMED.len() + 1, "{general}");
    let tools = view.hits.iter().filter(|(_, h)| matches!(h, Hit::Tool(_))).count();
    assert_eq!(tools, 5);
    // An option's −, on Advanced.
    let editor = view.editor_mut().unwrap();
    editor.tab = Tab::Advanced;
    editor.add_option();
    paint_modal(&mut view);
    assert!(view.hits.iter().any(|(_, h)| matches!(h, Hit::RemoveOption(0))));
    check(&view);
    kernel::scratch::remove_all(&p.dir);
}

/// The `+`'s drivers in the shared picker: ↓ ↵ adds the next one; Esc closes it first.
#[test]
fn the_list_s_tools_that_need_a_source_are_off_without_one() {
    use crate::views::sources::{Hit, Tool};
    let p = project("tools-off");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    paint_modal(&mut view);
    let tools: Vec<Tool> = view
        .hits
        .iter()
        .filter_map(|(_, h)| match h {
            Hit::Tool(t) => Some(*t),
            _ => None,
        })
        .collect();
    // Nothing selected: only Add and New Folder can be pressed (the rest drawn dimmed).
    assert_eq!(tools, vec![Tool::Add, Tool::Folder]);
    view.editor_mut().unwrap().add("server");
    paint_modal(&mut view);
    let tools = view.hits.iter().filter(|(_, h)| matches!(h, Hit::Tool(_))).count();
    assert_eq!(tools, 5, "a source selected: every tool");
    kernel::scratch::remove_all(&p.dir);
}

#[test]
fn a_list_of_the_modal_is_the_shared_picker() {
    use crate::views::sources::Choice;
    use ui_components::{Viewer as _, ViewerKey};
    let p = project("picker");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.open_popup(Choice::AddDriver);
    paint_modal(&mut view);
    assert!(view.picker.is_open());
    assert!(view.edit_key(ViewerKey::Escape));
    assert!(!view.picker.is_open() && view.popup.is_none(), "Esc closes the list, not the modal");
    assert_eq!(view.take_action(), None);
    let before = view.editor().map_or(0, |e| e.entries.len());
    view.open_popup(Choice::AddDriver);
    assert!(view.edit_key(ViewerKey::Enter));
    assert_eq!(view.editor().map_or(0, |e| e.entries.len()), before + 1, "a source added");
    assert!(!view.picker.is_open());
    kernel::scratch::remove_all(&p.dir);
}

/// A source dragged in the list (the shared tree) onto a folder: past a few pixels it's a
/// drag, the folder lit; let go, the source is in it. A press without moving isn't a drag.
#[test]
fn a_dragged_source_goes_into_a_folder() {
    use crate::views::sources::Hit;
    use crate::views::sources::rows::RowKey;
    use ui_components::Viewer as _;
    let p = project("drag");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    assert!(view.command("ds:top-folder:project"));
    view.type_text("prod");
    let folder = view.editor().unwrap().selected_folder.unwrap();
    view.editor_mut().unwrap().add("server");
    paint_modal(&mut view);
    let at = |view: &SourcesView, hit: &dyn Fn(&Hit) -> bool| {
        let r = view.hits.iter().find(|(_, h)| hit(h)).map(|(r, _)| *r).unwrap();
        kernel::Point::new(r.min_x() + 60.0, r.min_y() + r.size.height / 2.0)
    };
    let from = at(&view, &|h| matches!(h, Hit::Row(_)));
    let into = at(&view, &|h| matches!(h, Hit::Folder(id, _) if *id == folder));
    view.click(from);
    assert!(!view.tree.list().is_dragging(), "a press isn't a drag");
    assert!(view.drag(into));
    assert!(view.tree.list().is_dragging());
    assert_eq!(view.tree.list().drop_target(), Some(&RowKey::Folder(folder)), "the folder lit");
    paint_modal(&mut view);
    view.release();
    assert!(!view.tree.list().is_dragging());
    let source = &view.editor().unwrap().entries.last().unwrap().source;
    assert_eq!(source.folder, Some(folder), "moved into it");
    kernel::scratch::remove_all(&p.dir);
}

/// A form taller than its room scrolls by its thumb: pressed and dragged down, it moves (no
/// field gets the keys).
#[test]
fn the_form_s_thumb_is_dragged() {
    use ui_components::Viewer as _;
    let p = project("thumb");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.editor_mut().unwrap().add("server");
    let mut text = text_layout::TextSystem::new();
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    let mut scene = render_api::Scene::default();
    view.paint(ui_components::ViewerPaint {
        bounds: kernel::Rect::new((0.0, 0.0), (1100.0, 320.0)),
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
    assert_eq!(view.form_scroll, 0.0);
    let focus = view.focus.clone();
    // Along the form's right edge (its lane reaches past the fields).
    let area = view.form_area;
    let on = (area.min_y() as u32..area.max_y() as u32)
        .flat_map(|y| (area.min_x() as u32..1100).map(move |x| (x, y)))
        .map(|(x, y)| kernel::Point::new(x as f32, y as f32))
        .find(|p| view.form_bar.contains(*p))
        .expect("the form's scrollbar");
    let at = kernel::Point::new(on.x + 1.0, on.y + 2.0);
    assert_eq!(view.click(at), None);
    assert!(view.drag(kernel::Point::new(at.x, at.y + 30.0)));
    assert!(view.form_scroll > 0.0, "the form moved");
    assert!(view.release());
    assert_eq!(view.focus, focus, "no field took it");
    kernel::scratch::remove_all(&p.dir);
}

/// The wheel goes to the part under the mouse, through the window's controls: an open
/// list over everything, else the sources' list over it, else the form.
#[test]
fn the_wheel_goes_to_the_part_under_the_mouse() {
    use crate::views::sources::Choice;
    use ui_components::Viewer as _;
    let p = project("wheel");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    for _ in 0..40 {
        view.editor_mut().unwrap().add("server");
    }
    let mut text = text_layout::TextSystem::new();
    let palette = ui_components::Palette::dark();
    let icons = icons::Icons::builtin();
    let mut scene = render_api::Scene::default();
    view.paint(ui_components::ViewerPaint {
        bounds: kernel::Rect::new((0.0, 0.0), (1100.0, 320.0)),
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
    let list = view.list_area;
    view.hover(kernel::Point::new(list.min_x() + 20.0, list.min_y() + 20.0));
    assert!(view.scroll(0.0, 30.0));
    assert!(view.tree.list().offset() > 0.0 && view.form_scroll == 0.0, "the list moved");
    let form = view.form_area;
    view.hover(kernel::Point::new(form.min_x() + 40.0, form.min_y() + 40.0));
    let listed = view.tree.list().offset();
    assert!(view.scroll(0.0, 30.0));
    assert!(view.form_scroll > 0.0 && view.tree.list().offset() == listed, "the form moved");
    // A list opened under the mouse (it hasn't moved since): the list's wheel, nothing else.
    view.open_popup(Choice::AddDriver);
    paint_modal(&mut view);
    let (listed, formed) = (view.tree.list().offset(), view.form_scroll);
    view.scroll(0.0, 30.0);
    assert_eq!((view.tree.list().offset(), view.form_scroll), (listed, formed));
    kernel::scratch::remove_all(&p.dir);
}

/// Tab (⇧Tab back) and ↑ ↓ move the keys along a driver's fields in the editor's order,
/// around the ends, the text typed going to the one reached; on the filter's row ↑ ↓ move
/// the selection instead, the keys staying in the filter.
#[test]
fn tab_and_the_arrows_follow_the_fields_and_the_filter_row() {
    use ui_components::{KeyReach, TextEditing as _, ViewerKey};
    let p = project("order");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.editor_mut().unwrap().add("server");
    view.editor_mut().unwrap().add("server");
    let order = view.editor().unwrap().texts();
    assert!(order.len() > 3 && order.contains(&Field::Password), "{order:?}");
    view.focus = Some(order[0].clone());
    for field in order.iter().skip(1).chain(order.first()) {
        assert!(view.edit_key(ViewerKey::Tab));
        assert_eq!(view.focus(), Some(field), "Tab: the next, around the end");
    }
    let back = KeyReach { word: false, extend: true };
    assert!(view.edit_key_with(ViewerKey::Tab, back));
    assert_eq!(view.focus(), order.last(), "⇧Tab: the one before");
    assert!(view.edit_key(ViewerKey::Down));
    assert_eq!(view.focus(), order.first(), "↓ as Tab in the form");
    assert!(view.edit_key(ViewerKey::Up));
    assert_eq!(view.focus(), order.last(), "↑ as ⇧Tab");
    // The keys went along: typed into the field reached.
    assert!(view.edit_key(ViewerKey::Down) && view.edit_key(ViewerKey::Down));
    assert_eq!(view.focus(), Some(&Field::Comment));
    view.type_text("a note");
    assert_eq!(view.editor().unwrap().comment.text(), "a note");
    // The filter's row: the selection moves, the keys stay in the filter.
    view.focus = Some(Field::Filter);
    let before = view.editor().unwrap().selected;
    assert!(view.edit_key(ViewerKey::Up));
    assert_ne!(view.editor().unwrap().selected, before, "another source selected");
    assert_eq!(view.focus(), Some(&Field::Filter));
    assert!(view.edit_key(ViewerKey::Down));
    assert_eq!(view.editor().unwrap().selected, before);
    view.type_text("zz");
    assert_eq!(view.editor().unwrap().filter.text(), "zz");
    kernel::scratch::remove_all(&p.dir);
}

/// The list's filter is the app's search field among the modal's fields: a press gives it
/// the keys (and takes them from another field: one caret), typing filters, ⌘A selects it
/// all, its × empties it and the list is filtered again.
#[test]
fn the_filter_is_the_shared_search_field_with_one_focus() {
    use crate::views::sources::Hit;
    use kernel::{Point, Rect};
    use ui_components::{Viewer as _, ViewerCursor};
    let p = project("search");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.editor_mut().unwrap().add("server");
    paint_modal(&mut view);
    let rect = |view: &SourcesView, field: Field| {
        view.hits.iter().find(|(_, h)| *h == Hit::Field(field.clone())).map(|(r, _)| *r).unwrap()
    };
    let filter = rect(&view, Field::Filter);
    let comment = rect(&view, Field::Comment);
    let mid = |r: Rect| Point::new(r.min_x() + 30.0, r.min_y() + r.size.height / 2.0);
    view.click(mid(comment));
    assert_eq!(view.focus(), Some(&Field::Comment));
    view.click(mid(filter));
    assert_eq!(view.focus(), Some(&Field::Filter), "one focus: the filter's");
    view.type_text("zzz");
    assert_eq!(view.editor().unwrap().comment.text(), "", "the other field untouched");
    assert_eq!(view.editor().unwrap().selected, None, "nothing kept by the filter");
    assert!(view.command("select_all"));
    assert_eq!(view.selected_text().as_deref(), Some("zzz"), "⌘A");
    paint_modal(&mut view);
    let x = Point::new(filter.max_x() - 17.0, filter.min_y() + filter.size.height / 2.0);
    view.hover(x);
    assert_eq!(view.cursor_at(x), Some(ViewerCursor::Pointer), "a hand on ×");
    view.click(x);
    assert_eq!(view.editor().unwrap().filter.text(), "");
    assert!(view.editor().unwrap().selected.is_some(), "× filtered again");
    kernel::scratch::remove_all(&p.dir);
}

/// Esc in the filter clears it first (the modal stays); once empty, Esc closes (here it
/// asks first: a source was added).
#[test]
fn esc_clears_the_filter_first() {
    use ui_components::{Viewer as _, ViewerKey};
    let p = project("esc");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.editor_mut().unwrap().add("server");
    view.focus = Some(Field::Filter);
    view.type_text("shop");
    assert!(view.edit_key(ViewerKey::Escape));
    assert_eq!(view.editor().unwrap().filter.text(), "", "cleared");
    assert!(!view.asks_to_discard() && view.take_action().is_none(), "still open");
    assert_eq!(view.focus(), Some(&Field::Filter));
    assert!(view.edit_key(ViewerKey::Escape));
    assert!(view.asks_to_discard(), "then it's closing");
    kernel::scratch::remove_all(&p.dir);
}

/// The password is never copied nor cut (the cut is the modal's all the same); another
/// field's selection is, a cut with nothing selected isn't used, a newline typed is dropped.
#[test]
fn the_password_is_never_copied_nor_cut() {
    use ui_components::Viewer as _;
    let p = project("password");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.editor_mut().unwrap().add("server");
    view.focus = Some(Field::Password);
    view.type_text("hunter2");
    assert!(view.command("select_all"));
    assert_eq!(view.selected_text(), None, "never copied");
    assert!(view.command("cut"), "the modal's: nothing behind it gets it");
    assert_eq!(view.editor().unwrap().current().unwrap().password.text(), "hunter2", "not cut");
    view.focus = Some(Field::Comment);
    view.type_text("a\nb");
    assert_eq!(view.editor().unwrap().comment.text(), "ab", "a newline isn't a space");
    assert!(!view.command("cut"), "nothing selected: not used");
    assert!(view.command("select_all"));
    assert_eq!(view.selected_text().as_deref(), Some("ab"));
    assert!(view.command("cut"));
    assert_eq!(view.editor().unwrap().comment.text(), "");
    assert!(view.command("undo"));
    assert_eq!(view.editor().unwrap().comment.text(), "ab");
    kernel::scratch::remove_all(&p.dir);
}

/// A press on a field gives it the keys and puts its caret; a second (or third) of a quick
/// series selects no word.
#[test]
fn a_second_click_on_a_field_selects_no_word() {
    use crate::views::sources::Hit;
    use ui_components::Viewer as _;
    let p = project("clicks");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    view.editor_mut().unwrap().add("server");
    view.focus = Some(Field::Name);
    view.type_text(" hello world");
    let named = view.editor().unwrap().name.text().to_owned();
    view.focus = None;
    paint_modal(&mut view);
    let field = |view: &SourcesView, f: Field| {
        let r = view.hits.iter().find(|(_, h)| *h == Hit::Field(f.clone())).map(|(r, _)| *r);
        let r = r.unwrap_or_else(|| panic!("{f:?} drawn"));
        kernel::Point::new(r.min_x() + r.size.width / 4.0, r.min_y() + r.size.height / 2.0)
    };
    let name = field(&view, Field::Name);
    assert_eq!(view.press(name, 1), None);
    assert_eq!(view.focus(), Some(&Field::Name), "the keys to it");
    for clicks in [2, 3] {
        view.press(name, clicks);
        view.release();
        assert_eq!(view.selected_text(), None, "{clicks} clicks: nothing selected");
    }
    // The field's part itself, however many clicks it's told of: the caret only.
    let hits = view.hits.clone();
    let input = &mut view.editor_mut().unwrap().name;
    let mut part =
        crate::views::sources::fields::FieldPart { field: Field::Name, input, hits: &hits };
    for clicks in [2, 3] {
        assert_eq!(
            ui_components::control::Control::press(&mut part, name, clicks),
            ui_components::control::Press::Held
        );
        assert_eq!(part.input.selected_text(), "", "{clicks} clicks: no word, nothing");
    }
    // Another field pressed: the keys go to it.
    let comment = field(&view, Field::Comment);
    view.press(comment, 1);
    view.release();
    view.type_text("x");
    assert_eq!(view.focus(), Some(&Field::Comment));
    assert_eq!(view.editor().unwrap().comment.text(), "x");
    assert_eq!(view.editor().unwrap().name.text(), named, "the name untouched");
    kernel::scratch::remove_all(&p.dir);
}

/// A folder folded by its chevron slides, as every tree's: the editor keeps the folds, the
/// tree slides from the rows it showed before.
#[test]
fn a_folder_folded_by_its_chevron_slides() {
    use crate::views::sources::Hit;
    use ui_components::{Upkeep as _, Viewer as _};
    let p = project("slide");
    let mut view = SourcesView::open(SourcesRequest::new(Arc::clone(&p.sessions)));
    assert!(view.command("ds:top-folder:project"));
    view.type_text("prod");
    let folder = view.editor().unwrap().selected_folder.unwrap();
    view.editor_mut().unwrap().add("server");
    let id = view.editor().unwrap().entries.last().unwrap().source.id;
    assert!(view.command(&format!("ds:source-move:{id}:{folder}")));
    paint_modal(&mut view);
    let r = view.hits.iter().find(|(_, h)| matches!(h, Hit::Folder(f, _) if *f == folder));
    let r = r.map(|(r, _)| *r).unwrap();
    // Its chevron, at the row's start.
    let chevron = kernel::Point::new(r.min_x() + 20.0, r.center().y);
    view.click(chevron);
    view.release();
    assert!(view.editor().unwrap().collapsed.contains(&folder), "closed");
    // The rows listed again (as the next paint does, without its time): they slide.
    view.fresh_rows();
    let source = super::rows::SourceRows::new(
        view.editor.as_ref().unwrap(),
        ((view.rows.0, &view.rows.1), &view.texts),
        None,
    );
    view.tree.shown_len(&source);
    assert!(view.is_animating(), "it slides");
    kernel::scratch::remove_all(&p.dir);
}
