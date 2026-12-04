//! What a console's runner shows, published to the views' model
//! ([`crate::application::console_state`]) at each change of its state.

use super::results::{result_tabs, result_view};
use super::*;
use kernel::sync::Locked;

impl Inner {
    /// What changed published to the views' model: the bar's state, the tabs and the results
    /// that changed, the profiles when they did. Each lock taken alone, never two at once.
    pub(super) fn publish(&self) {
        let snapshot = self.state().snapshot.clone();
        let (tabs, results) = {
            let all = self.results();
            let mut published = self.published.locked();
            let mut changed = Vec::new();
            for set in &all.sets {
                if published.results.get(&set.id) != Some(&set.generation) {
                    published.results.insert(set.id, set.generation);
                    changed.push((set.id, Shown::Rows(Arc::new(result_view(set.id, set)))));
                }
            }
            for plan in &all.plans {
                if published.results.get(&plan.id) != Some(&plan.generation) {
                    published.results.insert(plan.id, plan.generation);
                    changed.push((plan.id, Shown::Plan(Arc::new(plan.clone()))));
                }
            }
            let tabs = result_tabs(&all);
            published.results.retain(|id, _| tabs.iter().any(|t| t.id == *id));
            let moved = published.generation != Some(all.generation) || !changed.is_empty();
            published.generation = Some(all.generation);
            (moved.then_some(tabs), changed)
        };
        let profiles = {
            let kept = self.profiles();
            let mut published = self.published.locked();
            (published.profiles != Some(kept.generation)).then(|| {
                published.profiles = Some(kept.generation);
                Profiles {
                    list: kept.iter().map(crate::profile::store::ProfileBrief::of).collect(),
                    reports: kept
                        .iter()
                        .map(|p| (p.report.profile.id, Arc::clone(&p.report)))
                        .collect(),
                    facts: kept
                        .iter()
                        .filter_map(|p| Some((p.report.profile.id, Arc::clone(p.facts.as_ref()?))))
                        .collect(),
                }
            })
        };
        let publication = Publication { snapshot, tabs, results, profiles };
        self.shown_inbox.send(StateMessage::Published(Box::new(publication)));
    }
}
