//! What the view does with typed text and editing keys (its `TextEditing` side).

use super::*;

impl crate::TextEditing for LogView {
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        let (first, len) = {
            let lines = self.log.lock();
            (lines.dropped, lines.entries.len() as u64)
        };
        if len == 0 {
            return false;
        }
        let last = first + len - 1;
        let at = self.selection.map(|(_, b)| b);
        let page = ((self.text_area.size.height / self.row_height).floor() as u64).max(1);
        match key {
            ViewerKey::Down => self.select(at.map_or(first, |l| (l + 1).min(last)), false),
            ViewerKey::Up => {
                self.select(at.map_or(last, |l| l.saturating_sub(1).max(first)), false)
            }
            ViewerKey::PageDown => self.select(at.map_or(first, |l| (l + page).min(last)), false),
            ViewerKey::PageUp => {
                self.select(at.map_or(first, |l| l.saturating_sub(page).max(first)), false);
            }
            ViewerKey::Home => {
                self.scroll = 0.0;
                self.follow = false;
            }
            ViewerKey::End => self.set_follow(true),
            ViewerKey::Escape => return self.selection.take().is_some(),
            ViewerKey::Enter => {
                let Some(link) = at.and_then(|l| self.link_of(l)) else { return false };
                self.action = Some(link);
            }
            _ => return false,
        }
        true
    }
}
