//! What a rule says: a node's share of the time, the step and the ranges it points at, the SQL it suggests (an index, ANALYZE, VACUUM, a setting).

use super::*;

impl<'a> RuleContext<'a> {
    /// The node's own share of the time (else of the cost), 0–1.
    pub fn self_share(&self, id: NodeId) -> f64 {
        let d = self.derived(id);
        d.self_pct.or(d.cost_pct).unwrap_or(0.0)
    }

    /// The node's share of the time (else the cost) with its children, 0–1.
    pub fn inclusive_share(&self, id: NodeId) -> f64 {
        let t = &self.report.totals;
        let d = self.derived(id);
        match t.measure {
            Some(Measure::Time) => match (d.inclusive_ms, t.time_ms) {
                (Some(own), Some(all)) if all > 0.0 => (own / all).min(1.0),
                _ => 0.0,
            },
            Some(Measure::Cost) => match (self.node(id).estimates.total_cost, t.cost) {
                (Some(own), Some(all)) if all > 0.0 => (own / all).min(1.0),
                _ => 0.0,
            },
            None => 0.0,
        }
    }

    /// A node's words, as the findings name it.
    pub fn step(&self, id: NodeId) -> String {
        export::head(self.node(id))
    }

    /// `range` of the text sent, in the document.
    pub fn to_document(&self, range: Range<usize>) -> Range<usize> {
        let map = self.statement.map();
        map.to_document(range.start)..map.to_document(range.end)
    }

    /// Where the node's table is in the document (named once).
    pub fn node_range(&self, id: NodeId) -> Option<Range<usize>> {
        let object = self.node(id).object.as_ref()?;
        let range = self.map.table_range(object).or_else(|| {
            // SQLite names a table by its alias: the occurrence answering to it.
            let found = self.map.resolve(&object.name)?;
            Some(found.range.clone())
        })?;
        Some(self.to_document(range))
    }

    /// Where the node's `column` is compared in the document (once), else its table.
    pub fn column_range(&self, id: NodeId, column: &str) -> Option<Range<usize>> {
        let qualifiers = self.qualifiers(id);
        let refs: Vec<&str> = qualifiers.iter().map(String::as_str).collect();
        self.map
            .predicate_range(column, &refs)
            .map(|r| self.to_document(r))
            .or_else(|| self.node_range(id))
    }

    /// An index suggested on `table` — only when its indexes are known and none already
    /// starts with these columns (an index that may exist is never guessed; a partial one,
    /// on an expression or of another method is another index).
    pub fn create_index(&self, table: &TableRef, spec: IndexSpec) -> Option<Suggestion> {
        let facts = self.facts.table(table).filter(|f| f.knows_indexes())?;
        if spec.expression.is_none()
            && spec.method.is_none()
            && spec.where_clause.is_none()
            && facts.index_starting_with(&spec.columns).is_some()
        {
            return None;
        }
        suggest::create_index(&*self.dialect, table, (&spec, self.production && self.is_postgres()))
    }

    pub fn analyze_sql(&self, table: &TableRef) -> Option<Suggestion> {
        suggest::analyze(&*self.dialect, table)
    }

    pub fn vacuum_sql(&self, table: &TableRef) -> Option<Suggestion> {
        suggest::vacuum(&*self.dialect, table)
    }

    /// A setting's value in the profile's planner settings (PostgreSQL's `SETTINGS`).
    pub fn setting(&self, name: &str) -> Option<&str> {
        self.profile()
            .statement
            .settings
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .map(|s| s.value.trim_matches('\'').trim())
    }

    /// The node's ancestors, nearest first.
    pub fn ancestors(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let mut at = self.node(id).parent;
        std::iter::from_fn(move || {
            let here = at?;
            at = self.profile().get(here).and_then(|n| n.parent).filter(|p| *p != here);
            Some(here)
        })
        .take(self.profile().nodes.len())
    }
}
