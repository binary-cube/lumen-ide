//! Looking through wrappers while aligning two plans: the best one to look through, and
//! the pairs it gives.

use super::*;

impl Sides<'_> {
    /// The best wrapper to look through now (worth the most, past its cost); `None`: none
    /// meets.
    pub(super) fn best_wrap(&self, pairs: &[Pair], budget: u32) -> Option<Wrap> {
        let before: Vec<(usize, NodeId)> = pairs
            .iter()
            .enumerate()
            .filter_map(|(i, p)| if let Pair::Before(x) = p { Some((i, *x)) } else { None })
            .collect();
        let after: Vec<(usize, NodeId)> = pairs
            .iter()
            .enumerate()
            .filter_map(|(i, p)| if let Pair::After(y) = p { Some((i, *y)) } else { None })
            .collect();
        if before.is_empty() || after.is_empty() {
            return None;
        }
        let ys: Vec<NodeId> = after.iter().map(|(_, y)| *y).collect();
        let xs: Vec<NodeId> = before.iter().map(|(_, x)| *x).collect();
        // (worth, the edit).
        let mut best: Option<(f64, Wrap)> = None;
        let mut consider = |worth: f64, wrap: Wrap| {
            if worth > 0.0 && best.as_ref().is_none_or(|(w, _)| worth > *w + 1e-9) {
                best = Some((worth, wrap));
            }
        };
        for &(i, x) in &before {
            if self.na(x).children.is_empty() {
                continue;
            }
            let inner = self.align_in(&self.na(x).children, &ys, budget - 1);
            if meets(&inner, self) {
                consider(self.worth(&inner, budget - 1) - WRAP_COST, Wrap::Before(i, x, inner));
            }
        }
        for &(j, y) in &after {
            if self.nb(y).children.is_empty() {
                continue;
            }
            let inner = self.align_in(&xs, &self.nb(y).children, budget - 1);
            if meets(&inner, self) {
                consider(self.worth(&inner, budget - 1) - WRAP_COST, Wrap::After(j, y, inner));
            }
        }
        if before.len() * after.len() <= MAX_REPLACED {
            for &(i, x) in &before {
                for &(j, y) in &after {
                    let (cx, cy) = (&self.na(x).children, &self.nb(y).children);
                    if cx.is_empty() || cy.is_empty() {
                        continue;
                    }
                    let inner = self.align_in(cx, cy, budget - 1);
                    if meets(&inner, self) {
                        let worth = self.worth(&inner, budget - 1) - 1.5 * WRAP_COST;
                        consider(worth, Wrap::Both(i, x, j, y, inner));
                    }
                }
            }
        }
        best.map(|(_, wrap)| wrap)
    }
}

/// A wrapper looked through: the step it wraps paired with what its children met, the steps
/// they met taken out of what's left.
pub(super) fn unwrap_into(pairs: &mut Vec<Pair>, wrap: Wrap) {
    match wrap {
        Wrap::Before(i, x, inner) => {
            let met = matched_after(&inner);
            let inner: Vec<Pair> =
                inner.into_iter().filter(|p| !matches!(p, Pair::After(_))).collect();
            pairs[i] = Pair::BeforeWrap(x, inner);
            pairs.retain(|p| !matches!(p, Pair::After(y) if met.contains(y)));
        }
        Wrap::After(j, y, inner) => {
            let met = matched_before(&inner);
            let inner: Vec<Pair> =
                inner.into_iter().filter(|p| !matches!(p, Pair::Before(_))).collect();
            pairs[j] = Pair::AfterWrap(y, inner);
            pairs.retain(|p| !matches!(p, Pair::Before(x) if met.contains(x)));
        }
        Wrap::Both(i, x, j, y, inner) => {
            let (left, met): (Vec<Pair>, Vec<Pair>) =
                inner.into_iter().partition(|p| matches!(p, Pair::Before(_)));
            pairs[i] = Pair::BeforeWrap(x, left);
            pairs[j] = Pair::AfterWrap(y, met);
        }
    }
}
