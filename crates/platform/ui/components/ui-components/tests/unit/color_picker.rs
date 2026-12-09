use super::*;
use crate::Painter;

#[test]
fn hsva_round_trip() {
    for hex in [0xe5484d, 0x3b82f6, 0x10b981, 0x777777, 0x000000, 0xffffff] {
        let c = Rgba::rgb(hex);
        assert_eq!(from_hsva(to_hsva(c)).to_rgba8(), c.to_rgba8());
    }
}

/// Hex only (what the picker needs from a language here).
#[derive(Debug)]
struct Hex;

impl ColorProvider for Hex {
    fn find(&self, _: &str, _: &str) -> Vec<code_intelligence::ColorLiteral> {
        Vec::new()
    }
    fn parse(&self, _: &str) -> Option<code_intelligence::ColorLiteral> {
        None
    }
    fn format(&self, color: Rgba, _: ColorFormat) -> String {
        format!("{:?}", color.to_rgba8())
    }
}

/// A click outside never loses the color chosen: it's kept (applied); with nothing
/// changed the picker just closes.
#[test]
fn a_click_outside_keeps_the_chosen_color() {
    let mut picker = ColorPicker::default();
    let red = Rgba::rgb(0xe5484d);
    let format = ColorFormat::Hex;
    picker.open(Rect::new((0.0, 0.0), (10.0, 10.0)), (red, format), &Hex);
    picker.card = Rect::new((100.0, 100.0), (200.0, 200.0));
    let outside = Point::new(5.0, 5.0);
    assert_eq!(picker.mouse_down(outside, &Hex), Some(PickerAction::Cancel), "unchanged");
    let blue = Rgba::rgb(0x3b82f6);
    picker.set_color(blue, &Hex);
    match picker.mouse_down(outside, &Hex) {
        Some(PickerAction::Apply(color, _)) => assert_eq!(color.to_rgba8(), blue.to_rgba8()),
        other => panic!("kept, not given up: {other:?}"),
    }
}

/// As a control, the open picker takes the keys over the part under it (which keeps the
/// focus): typed text recolors it, ↵ is taken even with nothing to apply yet, ⌘A selects
/// its field, esc gives up.
#[test]
fn as_a_control_it_takes_the_keys_over_its_part() {
    use crate::control::{Control, Controls};
    let mut picker = ColorPicker::default();
    picker.open(Rect::new((0.0, 0.0), (10.0, 10.0)), (Rgba::rgb(0xe5484d), ColorFormat::Hex), &Hex);
    let (mut action, mut recolored) = (None, false);
    let mut field = ui_kit::TextInput::new("");
    let mut c = Controls::default();
    {
        let mut part = ColorPart {
            picker: &mut picker,
            colors: &Hex,
            action: &mut action,
            recolored: &mut recolored,
        };
        let mut parts: [&mut dyn Control; 2] = [&mut part, &mut field];
        c.focus(&mut parts, Some(1));
        assert_eq!(c.text(&mut parts, "0"), Some(0), "its field, not the one under it");
        assert_eq!(c.command(&mut parts, "select_all"), Some(0));
        assert_eq!(
            c.key(&mut parts, crate::ViewerKey::Escape, crate::KeyReach::default()),
            Some(0)
        );
        assert_eq!(c.focused(), Some(1), "the focus stays under it");
    }
    assert!(recolored, "typing recolored it");
    assert_eq!(action, Some(PickerAction::Cancel));
    assert_eq!(field.text(), "", "nothing reached the part under it");
}

/// Drawn: a part under the mouse (a format, a button) is lit (a frame asked), once; the
/// mouse gone from them, none is.
#[test]
fn its_parts_light_under_the_mouse() {
    let mut picker = ColorPicker::default();
    picker.set_viewport(Rect::new((0.0, 0.0), (1200.0, 800.0)), 1.0);
    picker.open(
        Rect::new((40.0, 40.0), (10.0, 10.0)),
        (Rgba::rgb(0xe5484d), ColorFormat::Hex),
        &Hex,
    );
    let palette = crate::palette::Palette::dark();
    let mut text = text_layout::TextSystem::new();
    picker.paint(Painter {
        text: &mut text,
        scene: &mut render_api::Scene::default(),
        palette: &palette,
        icons: &icons::Icons::builtin(),
    });
    let part = picker.parts.first().map(|(r, _)| r.center()).expect("its parts drawn");
    assert!(picker.hover(part));
    assert!(!picker.hover(part), "still on it: nothing new");
    assert!(picker.hover(Point::new(1190.0, 790.0)), "left");
}

/// Drawn while it appears, it asks for its own frames; in place, none.
#[test]
fn it_asks_for_its_own_frames_while_it_appears() {
    let clock = kernel::time::TestClock::stopped();
    let mut picker = ColorPicker::default();
    picker.set_viewport(Rect::new((0.0, 0.0), (1200.0, 800.0)), 1.0);
    picker.open(
        Rect::new((40.0, 40.0), (10.0, 10.0)),
        (Rgba::rgb(0xe5484d), ColorFormat::Hex),
        &Hex,
    );
    let palette = crate::palette::Palette::dark();
    let mut text = text_layout::TextSystem::new();
    let icons = icons::Icons::builtin();
    let mut painted = |picker: &mut ColorPicker| {
        let mut scene = render_api::Scene::default();
        picker.paint(Painter {
            text: &mut text,
            scene: &mut scene,
            palette: &palette,
            icons: &icons,
        });
        scene.frame_wish()
    };
    let wish = painted(&mut picker);
    assert_eq!(wish.wished().collect::<Vec<_>>(), [("color-picker", clock.now())]);
    clock.advance(std::time::Duration::from_secs(2));
    assert_eq!(painted(&mut picker).due(), None, "in place");
}
