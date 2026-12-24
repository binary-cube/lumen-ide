//! A preview's one-line field (the new name, the destination) as a form's control, with the
//! behavior these fields have: a press puts the caret there (no word nor line chosen, no
//! drag selecting), the keys move and erase one character at a time (never by word, never
//! extending a selection), what's typed loses its spaces (a name, a path) and `select_all`
//! chooses it whole. Tab isn't its own and doesn't move the focus (the page has no other
//! field). What reached it is told to the view by `edited`, which follows it (the plan, the
//! clashes).

use kernel::{Point, Rect};
use ui_components::ViewerKey;
use ui_components::control::{Control, Press};
use ui_components::tools::panel::KeyReach;
use ui_kit::TextInput;
use ui_kit::TextInputStyle;

/// The text's room inside a preview's field, in points.
const FIELD_PAD: f32 = 12.0;
/// The caret's width in a preview's field, in points.
const CARET_W: f32 = 1.5;

/// The look of a preview's field (the new name, the destination): the editor's input on the
/// form, its border in the accent while what's in it will do (`ok`), in the danger color
/// when not.
pub fn field_style(
    ds: &ui_components::ds::Ctx<'_>,
    font: text_layout::Font,
    ok: bool,
) -> TextInputStyle {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    TextInputStyle {
        font,
        background: p.input_background,
        border: p.input_border,
        border_focused: if ok { p.accent } else { p.danger },
        text: p.text,
        placeholder: p.text_muted,
        selection: p.selection,
        caret: p.caret,
        radius: px(ui_components::ds::radius::MD),
        border_width: ds.line(),
        padding: px(FIELD_PAD),
        caret_width: px(CARET_W).max(1.0),
        lead: 0.0,
        trail: 0.0,
    }
}

/// The edit command choosing the whole field.
const SELECT_ALL: &str = "select_all";

/// The field, where it was drawn, and the flag the view follows.
#[derive(Debug)]
pub struct NameField<'a> {
    pub input: &'a mut TextInput,
    /// Where it was drawn last (`None`: not drawn yet).
    pub area: Option<Rect>,
    /// Set when a key or a text reached it.
    pub edited: &'a mut bool,
}

impl Control for NameField<'_> {
    fn area(&self) -> Option<Rect> {
        self.area
    }

    fn press(&mut self, p: Point, _clicks: u32) -> Press {
        self.input.click(p.x);
        Press::Took
    }

    fn keeps_tab(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, _reach: KeyReach) -> bool {
        match key {
            ViewerKey::Backspace => self.input.backspace(false),
            ViewerKey::Delete => self.input.delete(),
            ViewerKey::Left => self.input.move_left(false, false),
            ViewerKey::Right => self.input.move_right(false, false),
            ViewerKey::Home => self.input.home(false),
            ViewerKey::End => self.input.end(false),
            _ => return false,
        }
        *self.edited = true;
        true
    }

    fn text(&mut self, typed: &str) -> bool {
        let typed: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
        self.input.insert(&typed);
        *self.edited = true;
        true
    }

    fn command(&mut self, id: &str) -> bool {
        if id != SELECT_ALL {
            return false;
        }
        self.input.select_all();
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/name_field.rs"]
mod tests;
