//! Files browsed into their group's provisional tab (plan 117): a file asked as browsed
//! (`Opening::Provisional`, with the setting on) is remembered until its tab is made, which
//! then takes the place of the group's provisional tab unchanged; a browsed read overtaken by
//! the next makes no tab. A provisional tab is kept once changed, pinned, moved, saved
//! elsewhere, asked for itself or by its command.

use super::*;
use crate::workbench::tab::keeping::{Keeping, Placement, TabFacts, placement};

/// What [`placement`] reads of `tab`.
fn facts(tab: &Tab) -> TabFacts {
    // Its text or its view changed (a picture turned, a diagram's shape moved).
    let dirty = tab.is_dirty();
    TabFacts {
        provisional: tab.keeping == Keeping::Provisional,
        dirty,
        empty_untitled: tab.untitled.is_some() && !dirty && tab.doc.buffer().is_empty(),
    }
}

/// How a file asked to open is served.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::workbench) enum Ready {
    /// A glance with browsing off: nothing opens.
    Skip,
    /// Opened; `browsed`: browsing, the file's canonical path (its tab, once made, is the
    /// provisional one; the files browsed before it overtaken), the keys left where they
    /// are (a list being walked), even when its tab was open already.
    Open { browsed: Option<PathBuf> },
}

impl Workbench {
    /// Gets ready for `asked`: browsed (the setting on), its canonical path given back;
    /// kept, a provisional tab or a browsed read of it is kept; a glance with the setting
    /// off, skipped.
    pub(in crate::workbench) fn ready_for(
        &mut self,
        asked: &workbench_model::FileOpening,
    ) -> Ready {
        let on = asked.is_provisional()
            && crate::config::settings().get(&crate::settings::PROVISIONAL_TABS);
        if asked.glance && !on {
            return Ready::Skip;
        }
        let Ok(path) = self.ports.disk.canonical(&asked.path).map(simplify_path) else {
            // Not on disk (a remote file still to be brought): a glance brings nothing (no
            // download, no tab, the keys left in the list); otherwise kept, as an open of it is.
            if asked.glance {
                return Ready::Skip;
            }
            return Ready::Open { browsed: None };
        };
        if on {
            return Ready::Open { browsed: Some(path) };
        }
        self.keep_reads(&path);
        if let Some(i) = self.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())) {
            self.keep_tab(i);
        }
        Ready::Open { browsed: None }
    }

    /// `open` run with `path` as the file browsed: a tab made for it meanwhile (read here, or
    /// its read come) is its group's provisional one. Said only while it runs, so no other
    /// open of it is ever taken for browsed.
    pub(in crate::workbench) fn as_browsed<T>(
        &mut self,
        path: &Path,
        open: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.file_work.browsing = Some(path.to_path_buf());
        let done = open(self);
        self.file_work.browsing = None;
        done
    }

    /// Tab `i` kept (no file browsed takes its place). `false`: it was kept already.
    pub fn keep_tab(&mut self, i: usize) -> bool {
        let Some(tab) = self.tabs.get_mut(i).filter(|t| t.keeping == Keeping::Provisional) else {
            return false;
        };
        tab.keeping = Keeping::Kept;
        true
    }

    /// Tab `i` is its group's provisional one.
    pub fn tab_provisional(&self, i: usize) -> bool {
        self.tabs.get(i).is_some_and(|t| t.keeping == Keeping::Provisional)
    }

    /// Provisional tabs changed since they were browsed (an edit of any kind: typed, pasted,
    /// a refactoring's, a view's own change), and all of them once the setting is off: kept.
    /// Cheap: a flag and the dirty bits a tab. `true`: one was.
    pub(in crate::workbench) fn keep_changed_tabs(&mut self) -> bool {
        let on = crate::config::settings().get(&crate::settings::PROVISIONAL_TABS);
        let mut kept = false;
        for tab in crate::workbench::tab::all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
            if tab.keeping == Keeping::Provisional && (!on || tab.is_dirty()) {
                tab.keeping = Keeping::Kept;
                kept = true;
            }
        }
        kept
    }

    /// `tab` placed in its group, the active one: in the place of the provisional tab when
    /// it's the file browsed last (or of an empty untitled tab alone), else beside the
    /// active one. `true`: it's the file browsed.
    pub(in crate::workbench) fn place_tab(&mut self, mut tab: Tab) -> bool {
        // A provisional tab changed since the last poll is kept first: one provisional tab
        // a group, never a changed one recycled.
        self.keep_changed_tabs();
        let browsed = self.file_work.browsing.as_deref().is_some_and(|p| tab.doc.path() == Some(p));
        if browsed {
            tab.keeping = Keeping::Provisional;
        }
        let tabs: Vec<TabFacts> = self.tabs.iter().map(facts).collect();
        match placement(&tabs, browsed) {
            Placement::Replace(i) => {
                let old = std::mem::replace(&mut self.tabs[i], tab);
                self.active = i;
                self.release_tab(old);
            }
            Placement::Insert => {
                self.tabs.insert((self.active + 1).min(self.tabs.len()), tab);
                self.active = (self.active + 1).min(self.tabs.len() - 1);
                if self.tabs.len() == 1 {
                    self.active = 0;
                }
            }
        }
        browsed
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/workbench/files/browsing.rs"]
mod tests;
