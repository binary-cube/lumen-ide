//! A table's structure from SQLite's catalog: its indexes, primary and foreign keys, the source of a rebuild.

use super::*;

/// `table`'s structure, from the catalog (see the module's doc).
pub fn structure(conn: &Connection, table: &TableRef) -> Result<Structure, DbError> {
    let schema = schema_of(table);
    let (kind, sql) = definition(conn, table)?;

    let mut stmt = conn
        .prepare(
            "SELECT name, type, \"notnull\", dflt_value, pk, hidden \
             FROM pragma_table_xinfo(?1, ?2) ORDER BY cid",
        )
        .map_err(error)?;
    let rows = stmt
        .query_map(params![table.name, schema], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                r.get::<_, i64>(2)? != 0,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })
        .map_err(error)?;
    let clauses = if kind == TableKind::Table { column_clauses(&sql) } else { Vec::new() };
    let mut columns = Vec::new();
    for row in rows {
        let (name, declared, not_null, default, pk, hidden) = row.map_err(error)?;
        // A virtual table's hidden columns aren't the table's (`SELECT *` leaves them out).
        if hidden == 1 {
            continue;
        }
        let clause = clauses.iter().find(|c| c.name.eq_ignore_ascii_case(&name));
        let mut column = ColumnInfo::new(name, declared);
        column.nullable = !not_null;
        column.default = default;
        column.in_key = pk > 0;
        column.key_position = u16::try_from(pk).ok().filter(|p| *p > 0);
        column.collation = clause.and_then(|c| c.collation.clone());
        // 2: generated, virtual; 3: generated, stored. Its expression from the definition
        // (none found: an empty one, which a rebuild refuses rather than lose it).
        if hidden == 2 || hidden == 3 {
            column.generated = Some(Generated {
                expression: clause.and_then(|c| c.generated.clone()).unwrap_or_default(),
                stored: hidden == 3,
            });
        }
        columns.push(column);
    }

    let rowid = match kind {
        TableKind::View => false,
        TableKind::Table => {
            let without: Option<i64> = conn
                .query_row(
                    "SELECT wr FROM pragma_table_list WHERE schema = ?1 AND name = ?2 \
                     COLLATE NOCASE",
                    params![schema, table.name],
                    |r| r.get(0),
                )
                .optional()
                .map_err(error)?;
            without != Some(1)
        }
    };
    // `AUTOINCREMENT` is only allowed on an `INTEGER PRIMARY KEY`: the table's one key.
    if rowid && has_word(&sql, "AUTOINCREMENT") {
        let key: Vec<usize> =
            columns.iter().enumerate().filter(|(_, c)| c.in_key).map(|(i, _)| i).collect();
        if let [at] = key[..]
            && columns[at].declared_type.trim().eq_ignore_ascii_case("integer")
        {
            columns[at].auto_increment = true;
        }
    }

    let (indexes, _) =
        if kind == TableKind::Table { indexes(conn, table)? } else { Default::default() };
    let foreign_keys =
        if kind == TableKind::Table { foreign_keys(conn, table)? } else { Vec::new() };
    Ok(Structure { table: table.clone(), columns, indexes, foreign_keys, rowid, lines: false })
}

/// `table`'s indexes, by name, and the names of those `CREATE INDEX` made on expressions or
/// with a `WHERE` (made again from their SQL, not from their columns, by a rebuild).
pub(super) fn indexes(
    conn: &Connection,
    table: &TableRef,
) -> Result<(Vec<IndexInfo>, Vec<String>), DbError> {
    let schema = schema_of(table);
    let mut stmt = conn
        .prepare(
            "SELECT name, \"unique\", origin, partial FROM pragma_index_list(?1, ?2) \
             ORDER BY name COLLATE NOCASE",
        )
        .map_err(error)?;
    let listed = stmt
        .query_map(params![table.name, schema], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)? != 0,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)? != 0,
            ))
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    let mut columns_of = conn
        .prepare(
            "SELECT cid, name, \"desc\" FROM pragma_index_xinfo(?1, ?2) WHERE key = 1 \
             ORDER BY seqno",
        )
        .map_err(error)?;
    let mut sql_of = conn
        .prepare(&format!(
            "SELECT sql FROM {}.sqlite_schema WHERE type = 'index' AND name = ?1",
            quote(schema)
        ))
        .map_err(error)?;
    let mut indexes = Vec::new();
    let mut as_written = Vec::new();
    for (name, unique, origin, partial) in listed {
        let key = columns_of
            .query_map(params![name, schema], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)? != 0))
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        // An expression's column is -2 (and has no name).
        let expression = key.iter().any(|(cid, _, _)| *cid == -2);
        let implicit = origin != "c";
        if !implicit && (partial || expression) {
            as_written.push(name.clone());
        }
        // A partial index's condition, from its own SQL.
        let predicate = if partial {
            sql_of
                .query_row(params![name], |r| r.get::<_, Option<String>>(0))
                .ok()
                .flatten()
                .and_then(|sql| database::sqlite::index_predicate(&sql))
        } else {
            None
        };
        // All ascending (the usual): said by none.
        let descending: Vec<bool> =
            key.iter().filter(|(_, n, _)| n.is_some()).map(|(_, _, d)| *d).collect();
        let descending = if descending.contains(&true) { descending } else { Vec::new() };
        indexes.push(IndexInfo {
            name,
            columns: key.into_iter().filter_map(|(_, name, _)| name).collect(),
            unique,
            implicit,
            descending,
            predicate,
        });
    }
    Ok((indexes, as_written))
}

pub(super) fn fk_action(text: &str) -> FkAction {
    match text.to_ascii_uppercase().as_str() {
        "RESTRICT" => FkAction::Restrict,
        "CASCADE" => FkAction::Cascade,
        "SET NULL" => FkAction::SetNull,
        "SET DEFAULT" => FkAction::SetDefault,
        _ => FkAction::NoAction,
    }
}

/// The primary key's columns of `table` (in the key's order).
pub(super) fn primary_key(
    conn: &Connection,
    schema: &str,
    table: &str,
) -> Result<Vec<String>, DbError> {
    let mut stmt = conn
        .prepare("SELECT name FROM pragma_table_info(?1, ?2) WHERE pk > 0 ORDER BY pk")
        .map_err(error)?;
    let names = stmt.query_map(params![table, schema], |r| r.get::<_, String>(0)).map_err(error)?;
    names.collect::<Result<_, _>>().map_err(error)
}

/// `table`'s foreign keys (to tables of its own schema: SQLite's can't point elsewhere,
/// hence no schema on them). One pointing to its parent's key without naming it names
/// those columns.
pub(super) fn foreign_keys(
    conn: &Connection,
    table: &TableRef,
) -> Result<Vec<ForeignKey>, DbError> {
    let schema = schema_of(table);
    let mut stmt = conn
        .prepare(
            "SELECT id, \"table\", \"from\", \"to\", on_update, on_delete \
             FROM pragma_foreign_key_list(?1, ?2) ORDER BY id, seq",
        )
        .map_err(error)?;
    let rows = stmt
        .query_map(params![table.name, schema], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    let mut keys: Vec<(i64, ForeignKey, bool)> = Vec::new();
    for (id, parent, from, to, on_update, on_delete) in rows {
        let at = match keys.iter().position(|(k, _, _)| *k == id) {
            Some(at) => at,
            None => {
                let fk = ForeignKey {
                    name: None,
                    columns: Vec::new(),
                    table: TableRef::new(parent),
                    references: Vec::new(),
                    on_update: fk_action(&on_update),
                    on_delete: fk_action(&on_delete),
                };
                keys.push((id, fk, false));
                keys.len() - 1
            }
        };
        let (_, fk, implied) = &mut keys[at];
        fk.columns.push(from);
        match to {
            Some(to) => fk.references.push(to),
            None => *implied = true,
        }
    }
    let mut out = Vec::with_capacity(keys.len());
    for (_, mut fk, implied) in keys {
        if implied {
            fk.references = primary_key(conn, schema, &fk.table.name)?;
        }
        out.push(fk);
    }
    Ok(out)
}

/// What rebuilding `table` needs (see the module's doc), and whether foreign keys are on.
/// The indexes made on expressions or with a `WHERE` are made again from their own SQL
/// (their columns alone would lose what they index).
pub fn rebuild_source(conn: &Connection, table: &TableRef) -> Result<RebuildSource, DbError> {
    let schema = schema_of(table);
    let (kind, sql) = definition(conn, table)?;
    if kind == TableKind::View {
        return Err(DbError::Unsupported(format!("rebuilding the view {table}")));
    }
    let mut structure = structure(conn, table)?;
    let (_, as_written) = indexes(conn, table)?;
    structure.indexes.retain(|i| !as_written.contains(&i.name));

    let objects = format!(
        "SELECT type, name, tbl_name, sql FROM {}.sqlite_schema \
         WHERE type IN ('trigger', 'view', 'index') AND sql IS NOT NULL ORDER BY rowid",
        quote(schema)
    );
    let mut stmt = conn.prepare(&objects).map_err(error)?;
    let all = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;

    let mut triggers = Vec::new();
    let mut written_indexes = Vec::new();
    for (kind, name, owner, sql) in &all {
        if !owner.eq_ignore_ascii_case(&table.name) {
            continue;
        }
        let object = SchemaObject { name: name.clone(), sql: sql.clone() };
        if kind == "trigger" {
            triggers.push(object);
        } else if kind == "index" && as_written.contains(name) {
            written_indexes.push(object);
        }
    }
    // The views naming the table, and those naming them (each made after what it reads).
    let views: Vec<&(String, String, String, String)> =
        all.iter().filter(|(kind, ..)| kind == "view").collect();
    let mut named = vec![table.name.clone()];
    let mut taken = vec![false; views.len()];
    loop {
        let mut more = false;
        for (at, view) in views.iter().enumerate() {
            let reads = |w: &String| named.iter().any(|n| w.eq_ignore_ascii_case(n));
            if !taken[at] && names(&view.3).any(|w| reads(&w)) {
                taken[at] = true;
                named.push(view.1.clone());
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    let views = views
        .iter()
        .zip(&taken)
        .filter(|(_, taken)| **taken)
        .map(|(v, _)| SchemaObject { name: v.1.clone(), sql: v.3.clone() })
        .collect();

    let foreign_keys: i64 =
        conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).map_err(error)?;
    Ok(RebuildSource {
        table: SqliteTable { structure, checks: checks(&sql), triggers, written_indexes, views },
        foreign_keys: foreign_keys != 0,
    })
}
