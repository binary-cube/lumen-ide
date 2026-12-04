use super::*;
use std::sync::Arc;

/// A project with a file open, laid out, its project panel shown.
fn opened() -> (Workbench, kernel::Scratch) {
    let scratch = kernel::Scratch::new("keyed-card");
    std::fs::write(scratch.path().join("a.txt"), "a\n").unwrap();
    let dir = crate::workbench::canonical(scratch.path());
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), crate::workbench::Ports::local());
    wb.forget_projects();
    wb.resize(crate::workbench::PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&dir.join("a.txt")).unwrap();
    (wb, scratch)
}

/// The quads outlining a card in the theme's accent (the area's focus ring).
fn rings(wb: &mut Workbench) -> Vec<render_api::Quad> {
    let mut scene = Scene::default();
    wb.paint(&mut TextSystem::new(), &mut scene);
    let accent = wb.palette.accent;
    let ring = ui_workbench::ds::FocusRing::AREA;
    scene
        .layers()
        .iter()
        .flat_map(|l| l.quads.iter())
        .filter(|q| q.border_width > 0.0 && q.border_color == accent.with_alpha(ring.alpha))
        .copied()
        .collect()
}

/// The card whose content has the keyboard is outlined finely in the theme's accent; with
/// the keyboard in the editor, none is.
#[test]
fn the_card_with_the_keyboard_is_outlined() {
    let (mut wb, _scratch) = opened();
    let side = wb.tools.sides.first().map(|s| (s.dock, s.bounds)).expect("the project panel");
    wb.focus = Focus::Editor;
    assert!(rings(&mut wb).is_empty(), "the editor's keys: no card outlined");
    wb.focus = Focus::Side(side.0);
    let drawn = rings(&mut wb);
    let card = wb.tools.sides.first().map(|s| s.bounds).unwrap_or(side.1);
    assert!(drawn.iter().any(|q| q.bounds == card), "its card outlined: {drawn:?}");
    assert!(drawn.iter().all(|q| q.border_width == 1.0), "fine: one pixel at scale 1");
}
