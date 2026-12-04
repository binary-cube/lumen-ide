//! `Icicle` under the keys and the mouse: what a key, a press, a drag, the wheel and hover do to it.

use super::*;

impl Icicle {
    /// A press at `p`: a bar chosen and zoomed into (when it has children), a crumb, back.
    pub fn press(&mut self, p: Point) -> Option<IcicleEvent> {
        match self.hit(p)? {
            Hit::Back => self.back().then_some(IcicleEvent::Zoomed),
            Hit::Crumb(node) => self.zoom_to(node).then_some(IcicleEvent::Zoomed),
            Hit::Cell(i) => {
                let cell = self.cells_cached().get(i)?.clone();
                match cell.node {
                    Some(n) => {
                        self.selected = Some(n);
                        if !self.children[n].is_empty() {
                            self.zoom_to(Some(n));
                        }
                        Some(IcicleEvent::Selected(n))
                    }
                    // A merged bar: its parent zoomed into, so they're wide enough.
                    None => {
                        let parent = cell.merged.first().and_then(|&m| self.nodes[m].parent);
                        self.zoom_to(parent).then_some(IcicleEvent::Zoomed)
                    }
                }
            }
        }
    }

    pub fn hover(&mut self, p: Point) -> bool {
        let hit = self.hit(p);
        let changed = hit != self.hover;
        self.hover = hit;
        changed
    }

    pub fn leave(&mut self) -> bool {
        self.hover.take().is_some()
    }

    /// Scrolled down the levels (physical pixels).
    pub fn scroll(&mut self, dy: f32) -> bool {
        let depth = self.cells_cached().iter().map(|c| c.depth + 1).max().unwrap_or(0);
        let max = (depth as f32 * self.row_h - self.chart.size.height).max(0.0);
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, max);
        self.scroll != before
    }

    /// The keys: ↑ the parent, ↓ the widest child, ← → the siblings, ↵ zooms into the one
    /// chosen, ⌫ / Esc back, Home all. `true` if used.
    pub fn key(&mut self, key: ViewerKey) -> bool {
        let n = self.nodes.len();
        if n == 0 {
            return false;
        }
        let top = |s: &Self| s.focus.map_or_else(|| s.roots.clone(), |f| vec![f]);
        let next = match (key, self.selected) {
            (ViewerKey::Escape | ViewerKey::Backspace, _) => return self.back(),
            (ViewerKey::Home, _) => return self.zoom_to(None),
            (ViewerKey::Enter, Some(s)) => {
                return !self.children[s].is_empty() && self.zoom_to(Some(s));
            }
            (_, None) => top(self).first().copied(),
            (ViewerKey::Up, Some(s)) => {
                let parent = self.nodes[s].parent;
                if self.focus == Some(s) {
                    // Above the zoom: zoomed out a level.
                    self.zoom_to(parent);
                }
                parent.or(Some(s))
            }
            (ViewerKey::Down, Some(s)) => self.children[s]
                .iter()
                .copied()
                .max_by(|a, b| self.nodes[*a].value.total_cmp(&self.nodes[*b].value))
                .or(Some(s)),
            (ViewerKey::Left | ViewerKey::Right, Some(s)) => {
                let siblings = match self.nodes[s].parent {
                    Some(p) if self.focus != Some(s) => self.children[p].clone(),
                    _ => top(self),
                };
                let at = siblings.iter().position(|&x| x == s).unwrap_or(0);
                let to = if key == ViewerKey::Left {
                    at.checked_sub(1)
                } else {
                    Some(at + 1).filter(|&i| i < siblings.len())
                };
                to.map(|i| siblings[i]).or(Some(s))
            }
            _ => return false,
        };
        let changed = next != self.selected;
        self.select(next);
        changed
    }

    /// The tooltip at `p`: a bar's exact figures (a merged one's count), a crumb's name.
    pub fn tooltip_at(&self, p: Point) -> Option<Tip> {
        match self.hit(p)? {
            Hit::Cell(i) => {
                let c = self.cells_cached().get(i)?;
                let r = self.cell_rect(c);
                match c.node {
                    Some(n) if c.approx && !self.labels.approx.is_empty() => {
                        Some(Tip::new(r, format!("{}\n{}", self.nodes[n].tip, self.labels.approx)))
                    }
                    Some(n) => Some(Tip::new(r, self.nodes[n].tip.clone())),
                    None => {
                        let mut tip =
                            self.labels.merged.replace("{count}", &c.merged.len().to_string());
                        if let Some(format) = self.format {
                            tip = format!("{tip} · {}", format(c.value));
                        }
                        Some(Tip::new(r, tip))
                    }
                }
            }
            Hit::Back => {
                let r = self.crumbs.iter().find(|(_, h)| *h == Hit::Back)?.0;
                Some(Tip::new(r, self.labels.back.clone()))
            }
            Hit::Crumb(node) => {
                let r = self.crumbs.iter().find(|(_, h)| *h == Hit::Crumb(node))?.0;
                let label =
                    node.map_or_else(|| self.labels.all.clone(), |n| self.nodes[n].tip.clone());
                Some(Tip::new(r, label))
            }
        }
    }
}
