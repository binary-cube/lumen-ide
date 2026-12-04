//! What a press in the environments' view does.

use super::*;

impl EnvView {
    /// What a press in the environments' view does.
    pub(super) fn press_at(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        // Its parts: the name being typed (its caret moves), a cell (it takes the keys).
        if self.with_controls(|c, parts| c.press(parts, p, clicks)).is_some() {
            return self.action.take();
        }
        match top_hit(&self.hits, p) {
            Some(Hit::Tab(i)) => {
                self.finish_rename();
                if clicks >= 2 {
                    self.start_rename(i);
                } else {
                    self.tab = i;
                    self.focus = None;
                    self.scroll = 0.0;
                }
            }
            Some(Hit::AddEnvironment) => {
                self.finish_rename();
                let name = (1..)
                    .map(|n| if n == 1 { "new".to_owned() } else { format!("new-{n}") })
                    .find(|n| !self.names.contains(n))
                    .unwrap_or_default();
                self.names.push(name);
                self.lines.push(vec![Line::empty()]);
                self.tab = self.names.len() - 1;
                self.changed = true;
            }
            Some(Hit::OpenPublic) => self.open(http_requests::env::PUBLIC),
            Some(Hit::OpenPrivate) => self.open(http_requests::env::PRIVATE),
            // Taken by the cells (above).
            Some(Hit::Cell(..)) => {}
            Some(Hit::Private(row)) => {
                if let Some(line) = self.lines.get_mut(self.tab).and_then(|l| l.get_mut(row)) {
                    line.private = !line.private;
                    line.value.set_masked(line.private);
                }
                self.changed = true;
            }
            Some(Hit::Remove(row)) => {
                if let Some(lines) = self.lines.get_mut(self.tab) {
                    if row < lines.len() {
                        lines.remove(row);
                    }
                    if lines.is_empty() {
                        lines.push(Line::empty());
                    }
                }
                self.focus = None;
                self.changed = true;
            }
            None => {
                self.finish_rename();
                self.focus = None;
            }
        }
        self.action.take()
    }
}
