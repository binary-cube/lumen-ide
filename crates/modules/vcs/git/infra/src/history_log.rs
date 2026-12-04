//! A branch's log read through git.

use super::*;

impl GitRepository {
    /// A branch's log read through git.
    pub(super) fn read_log(&self, filter: &LogFilter, skip: usize, limit: usize) -> Vec<LogEntry> {
        let repo = self.local();
        let labels = self.labels(&repo);
        let mut tips: Vec<gix::ObjectId> = if filter.references.is_empty() {
            // Every branch, tag and `HEAD`: the whole graph, not only the current line.
            labels.keys().copied().filter(|id| repo.find_commit(*id).is_ok()).collect()
        } else {
            // Those references' lines (`main`, `origin/main`, `v1.2`).
            filter
                .references
                .iter()
                .filter_map(|name| {
                    let id = repo.rev_parse_single(name.as_str()).ok()?;
                    Some(id.object().ok()?.peel_to_commit().ok()?.id)
                })
                .collect()
        };
        tips.sort_unstable();
        tips.dedup();
        if tips.is_empty() {
            return Vec::new();
        }
        let text = filter.text.as_ref().and_then(|t| TextMatcher::new(t).ok().flatten());
        let found = |(id, parents): (gix::ObjectId, Vec<gix::ObjectId>)| {
            log_entry((&repo, &labels), (filter, text.as_ref()), (id, &parents))
        };
        match filter.order {
            LogOrder::Date => {
                let order = gix::traverse::commit::simple::CommitTimeOrder::NewestFirst;
                // A time window: the walk stops at its start.
                let sorting = match filter.since {
                    Some(seconds) => {
                        gix::revision::walk::Sorting::ByCommitTimeCutoff { order, seconds }
                    }
                    None => gix::revision::walk::Sorting::ByCommitTime(order),
                };
                let Ok(walk) = repo.rev_walk(tips).sorting(sorting).all() else {
                    return Vec::new();
                };
                walk.flatten()
                    .map(|info| (info.id, info.parent_ids.to_vec()))
                    .filter_map(found)
                    .skip(skip)
                    .take(limit)
                    .collect()
            }
            LogOrder::Topological => {
                let walk = gix::traverse::commit::topo::Builder::from_iters(
                    &repo.objects,
                    tips,
                    None::<Vec<gix::ObjectId>>,
                )
                .sorting(gix::traverse::commit::topo::Sorting::TopoOrder)
                .build();
                let Ok(walk) = walk else { return Vec::new() };
                walk.flatten()
                    .map(|info| (info.id, info.parent_ids.to_vec()))
                    .filter_map(found)
                    .skip(skip)
                    .take(limit)
                    .collect()
            }
        }
    }
}
