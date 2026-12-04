//! What a rule reads of the statement: its qualifiers, conditions and predicates, the objects with their aliases, an index's columns.

use super::*;

impl<'a> RuleContext<'a> {
    /// What the node's columns may be qualified by: its alias, its name, and the statement's
    /// aliases of its table.
    pub fn qualifiers(&self, id: NodeId) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(o) = self.object(id) {
            out.push(o.name.clone());
            if let Some(a) = &o.alias {
                out.push(a.clone());
            }
        }
        if let Some(t) = self.table_of(id) {
            for occ in self.map.tables().iter().filter(|o| same_table(&o.table, &t)) {
                if let Some(a) = &occ.alias {
                    out.push(a.clone());
                }
                out.push(occ.table.name.clone());
            }
        }
        out.dedup();
        out
    }

    /// The node's conditions of `kinds`, read.
    pub fn conditions(
        &self,
        id: NodeId,
        kinds: &[CondKind],
    ) -> impl Iterator<Item = &ParsedCondition> {
        self.conditions[id.index()].iter().filter(move |(k, _)| kinds.contains(k)).map(|(_, c)| c)
    }

    /// The predicates on the node's own columns that decide its rows (in its conditions of
    /// `kinds`; for a node whose engine doesn't say them, SQLite's, the top `WHERE`'s on its
    /// table).
    pub fn predicates(&self, id: NodeId, kinds: &[CondKind]) -> Vec<&Predicate> {
        let Some(object) = self.node(id).object.as_ref() else { return Vec::new() };
        let mine = self.object_with_aliases(id, object);
        self.conditions(id, kinds)
            .flat_map(|c| c.predicates.iter())
            .filter(|p| !p.in_or && mine.iter().any(|o| p.column.of_object(o)))
            .collect()
    }

    /// The top `WHERE`'s predicates on the node's table (unqualified ones only when the
    /// statement names one table, or the table's structure has the column).
    pub fn where_predicates(&self, id: NodeId) -> Vec<&Predicate> {
        let Some(w) = &self.where_condition else { return Vec::new() };
        let qualifiers = self.qualifiers(id);
        let facts = self.table_facts(id);
        let single = self.map.tables().len() == 1;
        w.predicates
            .iter()
            .filter(|p| !p.in_or)
            .filter(|p| match &p.column.qualifier {
                Some(q) => qualifiers.iter().any(|x| x.eq_ignore_ascii_case(q)),
                None => single || facts.and_then(|f| f.has_column(&p.column.name)) == Some(true),
            })
            .collect()
    }

    pub(super) fn object_with_aliases(&self, id: NodeId, object: &ObjectRef) -> Vec<ObjectRef> {
        let mut out = vec![object.clone()];
        for q in self.qualifiers(id) {
            out.push(ObjectRef { alias: Some(q), ..object.clone() });
        }
        out
    }

    /// `p` compares its column as stored: neither wrapped nor cast — or cast to a text type
    /// from a text column (PostgreSQL writes `(varchar_column)::text`, and an index on the
    /// column serves it).
    pub fn plain(&self, id: NodeId, p: &Predicate) -> bool {
        if p.wrapper.is_some() {
            return false;
        }
        let Some(ty) = &p.cast else { return true };
        if !texty(ty) {
            return false;
        }
        let column = self
            .table_facts(id)
            .and_then(|f| f.structure.as_ref())
            .and_then(|s| s.columns.iter().find(|c| p.column.is(&c.name)));
        column.is_none_or(|c| c.class == crate::TypeClass::Text)
    }

    /// The columns an index for the node's `predicates` would have: the equalities first
    /// (each once), then one range — columns compared as stored only ([`Self::plain`]).
    pub fn index_columns(&self, id: NodeId, predicates: &[&Predicate]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let add = |name: &str, out: &mut Vec<String>| {
            if !out.iter().any(|c| c.eq_ignore_ascii_case(name)) {
                out.push(name.to_owned());
            }
        };
        for p in predicates.iter().filter(|p| self.plain(id, p) && p.compare.is_equality()) {
            add(&p.column.name, &mut out);
        }
        if let Some(p) =
            predicates.iter().find(|p| self.plain(id, p) && p.compare == cond::Compare::Range)
        {
            add(&p.column.name, &mut out);
        }
        out
    }
}
