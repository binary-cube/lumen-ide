//! The range picker under the keys and the mouse: a press on a day or a preset, its fields typed into, its keys and commands.

use super::*;

impl DateRangePicker {
    /// A press at `p`. `None`: outside it (the caller closes it).
    pub fn press(&mut self, p: Point) -> Option<Option<PickerEvent>> {
        if !self.rect.contains(p) {
            return None;
        }
        let part = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
        if !matches!(part, Some(Part::From | Part::To)) {
            self.field = None;
        }
        Some(match part {
            Some(Part::Preset(i)) => {
                self.preset = Some(i);
                if let Some((a, b)) = self.presets.get(i).and_then(|p| p.range) {
                    self.set_range(a, b);
                }
                Some(PickerEvent::Preset(i))
            }
            Some(Part::Day(day)) => {
                self.pick(day);
                None
            }
            Some(Part::Prev) => {
                self.month = self.month.add_months(-1);
                None
            }
            Some(Part::Next) => {
                self.month = self.month.add_months(1);
                None
            }
            Some(Part::From) => {
                self.field = Some(PickerField::From);
                self.from.select_all();
                None
            }
            Some(Part::To) => {
                self.field = Some(PickerField::To);
                self.to.select_all();
                None
            }
            Some(Part::Cancel) => Some(PickerEvent::Cancel),
            Some(Part::Apply) => self.apply(),
            Some(Part::Inside) | None => None,
        })
    }

    pub(super) fn apply(&self) -> Option<PickerEvent> {
        let (a, b) = self.range()?;
        self.can_apply().then_some(PickerEvent::Apply(a, b))
    }

    /// The mouse at `p`: the end previewed. `true` if a redraw is needed.
    pub fn hover(&mut self, p: Point) -> bool {
        let part = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
        std::mem::replace(&mut self.hover, part) != part
    }

    /// Typed text, for the field with the keys. `false`: none has them.
    pub fn text_input(&mut self, typed: &str) -> bool {
        let Some(input) = self.field_mut() else { return false };
        input.insert(typed);
        self.read_fields();
        true
    }

    pub(super) fn field_mut(&mut self) -> Option<&mut TextInput> {
        match self.field? {
            PickerField::From => Some(&mut self.from),
            PickerField::To => Some(&mut self.to),
        }
    }

    /// What's selected in the field with the keys.
    pub fn selected_text(&self) -> Option<String> {
        let input = match self.field? {
            PickerField::From => &self.from,
            PickerField::To => &self.to,
        };
        let s = input.selected_text();
        (!s.is_empty()).then(|| s.to_owned())
    }

    /// An edit command for the field with the keys (⌘A, ⌘X, ⌘Z, ⇧⌘Z).
    pub fn command(&mut self, id: &str) -> bool {
        let Some(input) = self.field_mut() else { return false };
        if input.edit_command(id).is_none() {
            return false;
        }
        self.read_fields();
        true
    }

    /// A key: in a field, editing (Tab to the other, ↵ applies); else the days — the arrows
    /// move, Page Up / Down a month, Space / ↵ pick (↵ with a whole range: applied), Esc
    /// cancels.
    pub fn key(&mut self, key: ViewerKey, reach: KeyReach) -> Option<PickerEvent> {
        if key == ViewerKey::Escape {
            return Some(PickerEvent::Cancel);
        }
        if let Some(field) = self.field {
            let input = self.field_mut()?;
            match key {
                ViewerKey::Left => input.move_left(reach.word, reach.extend),
                ViewerKey::Right => input.move_right(reach.word, reach.extend),
                ViewerKey::Home => input.home(reach.extend),
                ViewerKey::End => input.end(reach.extend),
                ViewerKey::Backspace => input.backspace(reach.word),
                ViewerKey::Delete => input.delete(),
                ViewerKey::Tab => {
                    let next = if field == PickerField::From {
                        PickerField::To
                    } else {
                        PickerField::From
                    };
                    self.field = Some(next);
                    if let Some(input) = self.field_mut() {
                        input.select_all();
                    }
                    return None;
                }
                ViewerKey::Enter => return self.apply(),
                _ => return None,
            }
            self.read_fields();
            return None;
        }
        let day = self.cursor;
        let moved = match key {
            ViewerKey::Left => day.add_days(-1),
            ViewerKey::Right => day.add_days(1),
            ViewerKey::Up => day.add_days(-7),
            ViewerKey::Down => day.add_days(7),
            ViewerKey::PageUp => day.add_months(-1),
            ViewerKey::PageDown => day.add_months(1),
            ViewerKey::Home => day.first_of_month(),
            ViewerKey::End => Date { day: days_in_month(day.year, day.month), ..day },
            // A whole range: applied (Space picks anew).
            ViewerKey::Enter if self.range().is_some() => return self.apply(),
            ViewerKey::Enter => {
                self.pick(day);
                return None;
            }
            ViewerKey::Tab => {
                self.field = Some(PickerField::From);
                self.from.select_all();
                return None;
            }
            _ => return None,
        };
        self.cursor = moved;
        self.show(moved);
        None
    }

    /// A field has the keys (typing goes to it).
    pub fn typing(&self) -> bool {
        self.field.is_some()
    }

    /// The pointer is over a field (an I-beam).
    pub fn over_field(&self, p: Point) -> bool {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(p))
            .is_some_and(|(_, h)| matches!(h, Part::From | Part::To))
    }
}
