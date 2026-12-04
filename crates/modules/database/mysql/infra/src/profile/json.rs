//! MySQL's plan as JSON (`EXPLAIN FORMAT=JSON`) read into nodes.

use super::*;

/// Reads MySQL's and MariaDB's `EXPLAIN FORMAT=JSON` / MariaDB's `ANALYZE FORMAT=JSON`.
pub fn parse_json(json: &str, depth: ProfileDepth) -> Result<Profile, DbError> {
    let root: Json = serde_json::from_str(json.trim()).map_err(invalid)?;
    let map = root.as_object().ok_or_else(|| invalid("not an object"))?;
    let mut reader = JsonReader { profile: Profile::new(Default::default(), depth) };
    let mut found = false;
    for (key, v) in map {
        match (key.as_str(), v) {
            ("query_block", Json::Object(block)) => {
                found = true;
                reader.top_block(block);
            }
            // MariaDB's planning.
            ("query_optimization", Json::Object(o)) => {
                reader.profile.statement.planning_ms = o.get("r_total_time_ms").and_then(number);
            }
            (key, v) => reader.profile.statement.extra.push(Extra::new(key, extra_value(v))),
        }
    }
    if !found {
        return Err(invalid("no query_block"));
    }
    let mut profile = reader.profile;
    finish(&mut profile);
    Ok(profile)
}

pub(super) struct JsonReader {
    profile: Profile,
}

impl JsonReader {
    fn node_mut(&mut self, id: NodeId) -> &mut ProfileNode {
        &mut self.profile.nodes[id.index()]
    }

    /// The statement's own block: its contents become the plan's roots.
    fn top_block(&mut self, block: &Map<String, Json>) {
        for (key, v) in block {
            match key.as_str() {
                "select_id" => {}
                "cost_info" => {
                    if let Some(cost) = v.get("query_cost").and_then(number) {
                        self.profile.statement.extra.push(Extra::new(
                            "query_cost",
                            ExtraValue::Quantity(Quantity::new(cost, Unit::Cost)),
                        ));
                    }
                }
                "r_total_time_ms" => self.profile.statement.execution_ms = number(v),
                "message" => {
                    let mut node = ProfileNode::new(OpKind::Result, v.as_str().unwrap_or_default());
                    node.extra.push(Extra::new("message", extra_value(v)));
                    self.profile.push(None, node);
                }
                _ => {
                    if !self.content((None, None), (key, v)) {
                        self.profile.statement.extra.push(Extra::new(key.as_str(), extra_value(v)));
                    }
                }
            }
        }
    }

    /// One key of a body under `parent` (`None`: the plan's top): `true` if it made nodes.
    fn content(
        &mut self,
        (parent, role): (Option<NodeId>, Option<ChildRole>),
        (key, v): (&str, &Json),
    ) -> bool {
        match (key, v) {
            ("table", Json::Object(table)) => {
                self.table(parent, role, table);
                true
            }
            ("nested_loop", Json::Array(items)) => {
                let join =
                    self.profile.push(parent, ProfileNode::new(OpKind::NestedLoop, "Nested loop"));
                let node = self.node_mut(join);
                node.join = Some(JoinKind::Inner);
                node.role = role;
                for (i, item) in items.iter().enumerate() {
                    let role = Some(if i == 0 { ChildRole::Outer } else { ChildRole::Inner });
                    if let Json::Object(item) = item {
                        for (k, v) in item {
                            if !self.content((Some(join), role), (k, v)) {
                                let extra = Extra::new(k.as_str(), extra_value(v));
                                self.node_mut(join).extra.push(extra);
                            }
                        }
                    }
                }
                true
            }
            ("query_block", Json::Object(block)) => {
                self.sub_block(parent, role.or(Some(ChildRole::Subquery)), block);
                true
            }
            ("query_specifications", Json::Array(items)) => {
                for item in items {
                    if let Some(Json::Object(block)) = item.get("query_block") {
                        self.sub_block(parent, Some(ChildRole::Member), block);
                    }
                }
                true
            }
            (key, Json::Array(items)) if SUBQUERIES.contains(&key) => {
                for item in items {
                    self.subquery(parent, ChildRole::SubPlan, item);
                }
                true
            }
            ("materialized_from_subquery" | "materialized", Json::Object(m)) => {
                self.subquery(parent, ChildRole::Subquery, &Json::Object(m.clone()));
                true
            }
            ("expression_cache", Json::Object(m)) => {
                self.subquery(parent, ChildRole::SubPlan, &Json::Object(m.clone()));
                true
            }
            (key, Json::Object(inner)) => match operation(key) {
                Some((op, name)) => {
                    self.operation((parent, role), (op, name, inner));
                    true
                }
                None if inner
                    .keys()
                    .any(|k| matches!(k.as_str(), "table" | "nested_loop" | "query_block")) =>
                {
                    self.operation((parent, role), (OpKind::Other, key, inner));
                    true
                }
                None => false,
            },
            _ => false,
        }
    }

    /// A subquery's entry (`{ dependent, cacheable, query_block }`) as a sub-plan.
    fn subquery(&mut self, parent: Option<NodeId>, role: ChildRole, item: &Json) {
        let Json::Object(map) = item else { return };
        let Some(Json::Object(block)) = map.get("query_block") else {
            // MariaDB's expression cache wraps one.
            for (k, v) in map {
                self.content((parent, Some(role)), (k, v));
            }
            return;
        };
        let id = self.sub_block(parent, Some(role), block);
        for (k, v) in map.iter().filter(|(k, _)| *k != "query_block") {
            let extra = Extra::new(k.as_str(), extra_value(v));
            self.node_mut(id).extra.push(extra);
        }
    }

    /// A block of its own (`Select #n`): a node, its contents under it.
    fn sub_block(
        &mut self,
        parent: Option<NodeId>,
        role: Option<ChildRole>,
        block: &Map<String, Json>,
    ) -> NodeId {
        let select = block.get("select_id").and_then(number).map(|n| n as u32);
        let name = select.map_or_else(|| "Subquery".to_owned(), |n| format!("Select #{n}"));
        let id = self.profile.push(parent, ProfileNode::new(OpKind::Other, name));
        self.node_mut(id).role = role;
        self.body(id, block);
        id
    }

    /// An operation over what its object holds.
    fn operation(
        &mut self,
        (parent, role): (Option<NodeId>, Option<ChildRole>),
        (op, name, inner): (OpKind, &str, &Map<String, Json>),
    ) {
        let id = self.profile.push(parent, ProfileNode::new(op, name));
        self.node_mut(id).role = role;
        self.body(id, inner);
        let node = self.node_mut(id);
        // An ordering that needs no sort (the index's order) is no sort.
        if name == "Ordering"
            && !node
                .extra
                .iter()
                .any(|e| e.key == "using_filesort" && e.value == ExtraValue::Bool(true))
        {
            node.op = OpKind::Other;
        }
        if name == "Grouping" {
            let temp = node
                .extra
                .iter()
                .any(|e| e.key == "using_temporary_table" && e.value == ExtraValue::Bool(true));
            if temp {
                node.op = OpKind::Aggregate(AggStrategy::Hashed);
            }
        }
    }

    /// Every key of `map` under node `id`: what makes nodes, then its own figures.
    fn body(&mut self, id: NodeId, map: &Map<String, Json>) {
        for (key, v) in map {
            if self.content((Some(id), None), (key, v)) {
                continue;
            }
            scalar(self.node_mut(id), key, v);
        }
    }

    /// A table's access.
    fn table(&mut self, parent: Option<NodeId>, role: Option<ChildRole>, map: &Map<String, Json>) {
        let id = self.profile.push(parent, ProfileNode::new(OpKind::Other, ""));
        self.node_mut(id).role = role;
        self.body(id, map);
        let node = self.node_mut(id);
        let access = map.get("access_type").and_then(Json::as_str).unwrap_or_default().to_owned();
        let covering = map.get("using_index").is_some_and(truthy);
        node.op = match access.as_str() {
            "ALL" => OpKind::SeqScan,
            "system" => OpKind::Result,
            "" => OpKind::Other,
            _ if covering => OpKind::IndexOnlyScan,
            _ => OpKind::IndexScan,
        };
        let write =
            ["update", "delete", "insert"].into_iter().find(|w| map.get(*w).is_some_and(truthy));
        if let Some(write) = write {
            node.extra.push(Extra::new("access", ExtraValue::Text(node.op.id().to_owned())));
            node.op = OpKind::ModifyTable(match write {
                "update" => WriteKind::Update,
                "delete" => WriteKind::Delete,
                _ => WriteKind::Insert,
            });
        }
        node.name = if access.is_empty() {
            map.get("message").and_then(Json::as_str).unwrap_or("table").to_owned()
        } else {
            access.clone()
        };
        if !access.is_empty() {
            node.extra.push(Extra::new("access_type", ExtraValue::Text(access)));
        }
    }
}

/// One of a node's own keys into its place (what isn't known: an extra).
pub(super) fn scalar(node: &mut ProfileNode, key: &str, v: &Json) {
    let percent =
        |v: &Json| number(v).map(|n| ExtraValue::Quantity(Quantity::new(n, Unit::Percent)));
    let millis = |v: &Json| number(v).map(|n| ExtraValue::Quantity(Quantity::new(n, Unit::Millis)));
    match key {
        "table_name" => {
            let name = v.as_str().unwrap_or_default();
            let kind = if name.starts_with('<') { ObjectKind::Other } else { ObjectKind::Table };
            node.object = Some(ObjectRef::new(kind, name));
        }
        "access_type" | "using_index" | "update" | "delete" | "insert" | "select_id" => {}
        "key" => node.index = v.as_str().map(str::to_owned),
        "rows_examined_per_scan" | "rows" => node.estimates.rows = number(v),
        "cost_info" => {
            if let Json::Object(costs) = v {
                node.estimates.total_cost = costs.get("prefix_cost").and_then(number);
                for (k, c) in costs {
                    let value = match number(c) {
                        Some(n) if k != "data_read_per_join" => {
                            ExtraValue::Quantity(Quantity::new(n, Unit::Cost))
                        }
                        _ => extra_value(c),
                    };
                    node.extra.push(Extra::new(format!("cost_info.{k}"), value).in_group("Cost"));
                }
            }
        }
        // MariaDB 11's own cost.
        "cost" => {
            node.estimates.total_cost = number(v);
        }
        "attached_condition" | "where_condition" => {
            if let Some(text) = v.as_str() {
                node.conditions.push(Condition::new(CondKind::Filter, text));
            }
        }
        "index_condition" | "pushed_index_condition" => {
            if let Some(text) = v.as_str() {
                node.conditions.push(Condition::new(CondKind::IndexCond, text));
            }
        }
        "having_condition" => {
            if let Some(text) = v.as_str() {
                node.conditions.push(Condition::new(CondKind::Other("Having".into()), text));
            }
        }
        "sort_key" => {
            if let Some(text) = v.as_str() {
                node.conditions.push(Condition::new(CondKind::SortKey, text));
            }
        }
        "r_loops" => node.actuals.loops = number(v),
        "r_rows" | "r_output_rows" => node.actuals.rows = number(v),
        "r_total_time_ms" => node.actuals.total_ms = number(v),
        "filtered" | "r_filtered" | "r_total_filtered" => {
            if let Some(value) = percent(v) {
                node.extra.push(Extra::new(key, value));
            }
        }
        "r_table_time_ms" | "r_other_time_ms" => {
            if let Some(value) = millis(v) {
                node.extra.push(Extra::new(key, value));
            }
        }
        _ => node.extra.push(Extra::new(key, extra_value(v))),
    }
}

/// MariaDB's figures made per loop (it says the time of all loops), a filter's rows
/// removed from its `r_filtered`, the I/O-free totals; the plan's size noted.
pub(super) fn finish(profile: &mut Profile) {
    for node in &mut profile.nodes {
        let extra =
            |key: &str| node.extra.iter().find(|e| e.key == key).and_then(|e| e.value.number());
        let (table_ms, other_ms, filtered) =
            (extra("r_table_time_ms"), extra("r_other_time_ms"), extra("r_filtered"));
        let loops = node.actuals.loops.filter(|l| *l > 0.0);
        let spent = match (table_ms, other_ms) {
            (None, None) => node.actuals.total_ms,
            (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
        };
        if let (Some(spent), Some(loops)) = (spent, loops) {
            node.actuals.total_ms = Some(spent / loops);
        }
        if node.actuals.loops == Some(0.0) {
            node.actuals.never_executed = true;
        }
        let filters = node.conditions.iter().any(|c| c.kind == CondKind::Filter);
        if let (Some(rows), Some(kept), true) = (node.actuals.rows, filtered, filters) {
            let kept = (kept / 100.0).clamp(0.0, 1.0);
            if kept < 1.0 {
                let left = rows * kept;
                node.actuals.rows_removed_by_filter = Some(rows - left);
                node.actuals.rows = Some(left);
            }
        }
    }
    profile.mark_size();
}
