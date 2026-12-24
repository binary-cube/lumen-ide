//! The list's rows drawn by the shared tree (see `rows`): what only a paint knows is made
//! here first — each row's age (said again only when the minute or the rows change), what
//! its terminal holds now, the memories written once for their value, the texts in the
//! interface's language.

use ui_components::ViewerPaint;
use ui_components::ds::{Ctx, ScenePen};
use ui_components::list_view::RowLook;

use super::rows::{Painted, source};
use super::{Row, SessionsPanel, now};
use i18n::t;

/// A sleeping session's sign on its row (its terminal's tab shows the same).
pub(super) const ASLEEP_ICON: &str = "moon";
/// The most memories kept written (a list's sessions with a tab open).
const MEMORIES: usize = 64;
/// How often the ages are said again (seconds): the shortest they tell is a minute.
const AGE_STEP: i64 = 30;
/// The rows past each end of the view whose terminals are asked too (rows): those sliding in
/// while a folder opens or closes show what they hold as they come.
const HELD_MARGIN: usize = 16;

impl SessionsPanel {
    pub(super) fn paint_rows(&mut self, ctx: &mut ViewerPaint<'_>, ds: &Ctx<'_>) {
        // Shown: what the sessions' terminals hold is asked meanwhile.
        crate::follow::panel_drawn();
        self.said_ages();
        self.held_now(ds.px(super::rows::ROW));
        let texts = self
            .texts
            .get_or_update(i18n::locale(), || (t("agents.show_more"), t("agents.favorite_gone")));
        let painted = Painted {
            look: Some(RowLook { icons: ctx.icons, palette: ds.palette }),
            texts: (texts.0.as_str(), texts.1.as_str()),
            ages: &self.ages,
            held: (self.held_from, &self.held),
            memories: &self.memories,
        };
        let source = source!(self, painted);
        let mut pen = ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds };
        self.tree.0.paint(&mut pen, (self.list, &source));
    }

    /// Each session's age said, when the rows or the half minute changed since.
    fn said_ages(&mut self) {
        let now = now();
        let at = (self.rows_generation, now / AGE_STEP);
        if self.ages_for == at && self.ages.len() == self.rows.len() {
            return;
        }
        self.ages_for = at;
        self.ages = self
            .rows
            .iter()
            .map(|row| match row {
                Row::Session { i, .. } => self
                    .sessions
                    .get(*i)
                    .map(|s| crate::age::short(now.saturating_sub(s.active)))
                    .unwrap_or_default(),
                _ => String::new(),
            })
            .collect();
    }

    /// What the terminal of each session in view holds now (its tab open), its memory written
    /// once: only the rows drawn are asked (each ask takes the follower's lock), `row`
    /// pixels tall.
    fn held_now(&mut self, row: f32) {
        let list = self.tree.0.list();
        let first = (list.offset() / row.max(1.0)) as usize;
        let shown = (self.list.size.height / row.max(1.0)).ceil() as usize + 1;
        self.held_from = first.saturating_sub(HELD_MARGIN);
        let end = first.saturating_add(shown + HELD_MARGIN).min(self.rows.len());
        self.held.clear();
        for row in self.rows.get(self.held_from..end).unwrap_or_default() {
            let state = match row {
                Row::Session { i, .. } => self
                    .sessions
                    .get(*i)
                    .and_then(|s| crate::follow::state_of(s.agent, &s.id))
                    .filter(|s| s.asleep || s.running || s.memory.is_some()),
                _ => None,
            };
            self.held.push(state);
        }
        let shown = || self.held.iter().flatten().filter_map(|s| s.memory);
        let missing = shown().any(|m| !self.memories.iter().any(|(v, _)| *v == m));
        if !missing {
            return;
        }
        // Full: kept are only those shown now, so none drawn loses its text.
        if self.memories.len() >= MEMORIES {
            let held = &self.held;
            self.memories.retain(|(v, _)| held.iter().flatten().any(|s| s.memory == Some(*v)));
        }
        for memory in self.held.iter().flatten().filter_map(|s| s.memory) {
            if !self.memories.iter().any(|(m, _)| *m == memory) {
                self.memories.push((memory, i18n::bytes(memory)));
            }
        }
    }

    /// What row `n`'s terminal held at the last paint (`None`: nothing, or not in view).
    pub(super) fn held_at(&self, n: usize) -> Option<contracts::sleep::SleepState> {
        self.held.get(n.checked_sub(self.held_from)?).copied().flatten()
    }
}
