use super::*;
use crate::multiline::MultilineField;

/// A field read only: chosen and copied as ever, never changed by a letter, a paste, a key
/// or a command; let go, it's a field again.
#[test]
fn a_field_read_only_is_chosen_and_copied_but_never_changed() {
    let mut field = MultilineField::default();
    field.set_text("kept");
    let mut read = ReadOnly { part: &mut field, locked: true };
    assert!(read.text("x"), "taken, so nothing around it gets it");
    assert!(read.paste("pasted"));
    assert!(read.key(ViewerKey::Backspace, KeyReach::default()));
    assert!(read.key(ViewerKey::Enter, KeyReach::default()));
    assert!(read.command("undo"), "taken, nothing done");
    assert!(read.command("cut"));
    assert!(read.command("select_all"), "chosen whole");
    assert_eq!(read.selected_text().as_deref(), Some("kept"), "copied");
    assert_eq!(field.text(), "kept", "unchanged");
    let mut open = ReadOnly { part: &mut field, locked: false };
    assert!(open.text("!"));
    assert_eq!(field.text(), "!", "a field again");
}

/// A part that counts what reaches it.
#[derive(Default)]
struct Counted {
    pressed: u32,
    hovered: u32,
}

impl Control for Counted {
    fn hit(&self, _p: Point) -> bool {
        true
    }
    fn press_with(&mut self, _p: Point, _clicks: u32, _mods: PressMods) -> Press {
        self.pressed += 1;
        Press::Held
    }
    fn hover(&mut self, _p: Option<Point>) -> bool {
        self.hovered += 1;
        true
    }
}

/// Read only, a field is still pressed (its text chosen with the mouse) and hovered.
#[test]
fn a_field_read_only_is_still_pressed_and_hovered() {
    let mut part = Counted::default();
    let mut read = ReadOnly { part: &mut part, locked: true };
    let p = Point::new(4.0, 4.0);
    assert!(read.hit(p));
    assert_eq!(read.press_with(p, 1, PressMods::default()), Press::Held);
    assert!(read.hover(Some(p)));
    assert_eq!((part.pressed, part.hovered), (1, 1));
}
