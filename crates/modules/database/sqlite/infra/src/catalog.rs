//! What SQLite's catalog says of a database: its schemas (`main`, `temp`, the attached
//! ones), their tables and views with a row estimate when `ANALYZE` left one
//! (`sqlite_stat1`: nothing is counted to list them), a table's structure from the
//! `table_xinfo`, `index_list` / `index_xinfo` and `foreign_key_list` pragmas (the columns'
//! collations and generated expressions from the table's definition), and what a rebuild
//! needs beyond it, read from `sqlite_schema`: the `CHECK` constraints of the table's
//! definition, its triggers, its indexes on expressions or with a `WHERE`, and the views
//! naming it. Every name is a bound
//! parameter, never written into the SQL.

mod definitions;
use definitions::*;
mod structure;
use std::collections::HashMap;
pub(crate) use structure::*;

use database::sqlite::{RebuildSource, SqliteTable};
use database::{
    ColumnBrief, ColumnInfo, DbError, FkAction, ForeignKey, Generated, IndexInfo, Routine,
    RoutineKind, SchemaObject, Structure, TableColumns, TableInfo, TableKeys, TableKind, TableRef,
};
use rusqlite::{Connection, OptionalExtension, params};

use crate::error;

/// The main database's schema: tables in it are named without one.
pub const MAIN: &str = "main";

/// `table`'s schema (`main` when it has none).
pub fn schema_of(table: &TableRef) -> &str {
    table.schema.as_deref().unwrap_or(MAIN)
}

/// A table of `schema`, as the domain names it (none for `main`'s).
pub fn table_ref(schema: &str, name: &str) -> TableRef {
    if schema.eq_ignore_ascii_case(MAIN) {
        TableRef::new(name)
    } else {
        TableRef::in_schema(schema, name)
    }
}

/// The schemas, in SQLite's order (`main`, `temp`, then those attached).
pub fn schemas(conn: &Connection) -> Result<Vec<String>, DbError> {
    let mut stmt =
        conn.prepare("SELECT name FROM pragma_database_list ORDER BY seq").map_err(error)?;
    let names = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(error)?;
    names.collect::<Result<_, _>>().map_err(error)
}

/// `schema`'s tables (and virtual tables) and views, by name — SQLite's own (`sqlite_…`)
/// and the shadow tables of virtual ones left out.
pub fn tables(conn: &Connection, schema: &str) -> Result<Vec<TableInfo>, DbError> {
    let mut stmt = conn
        .prepare(
            "SELECT name, type FROM pragma_table_list WHERE schema = ?1 \
             AND type IN ('table', 'view', 'virtual') AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' \
             ORDER BY name COLLATE NOCASE",
        )
        .map_err(error)?;
    let rows = stmt
        .query_map(params![schema], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(error)?;
    let estimates = estimates(conn, schema)?;
    let mut tables = Vec::new();
    for row in rows {
        let (name, kind) = row.map_err(error)?;
        let kind = if kind == "view" { TableKind::View } else { TableKind::Table };
        let rows = estimates.get(&name.to_ascii_lowercase()).copied();
        tables.push(TableInfo { table: table_ref(schema, &name), kind, rows });
    }
    Ok(tables)
}

/// Every column of `schema`'s tables and views in one query (`pragma_table_list` joined
/// with each one's `pragma_table_info`), in their order; a schema where that fails (a view
/// naming a table gone, a virtual table of a module not here) is read a table at a time,
/// those that fail left out.
pub fn catalog_columns(conn: &Connection, schema: &str) -> Result<Vec<TableColumns>, DbError> {
    const BULK: &str = "SELECT m.name, p.name, p.type, p.\"notnull\", p.dflt_value, p.pk \
         FROM pragma_table_list AS m JOIN pragma_table_info(m.name, m.schema) AS p \
         WHERE m.schema = ?1 AND m.type IN ('table', 'view', 'virtual') \
         AND m.name NOT LIKE 'sqlite\\_%' ESCAPE '\\' \
         ORDER BY m.name COLLATE NOCASE, p.cid";
    let bulk = || -> rusqlite::Result<Vec<TableColumns>> {
        let mut stmt = conn.prepare(BULK)?;
        let mut rows = stmt.query(params![schema])?;
        let mut all: Vec<TableColumns> = Vec::new();
        while let Some(r) = rows.next()? {
            let table: String = r.get(0)?;
            let column = brief(r, 1)?;
            match all.last_mut() {
                Some((last, columns)) if last.name == table => columns.push(column),
                _ => all.push((table_ref(schema, &table), vec![column])),
            }
        }
        Ok(all)
    };
    match bulk() {
        Ok(all) => Ok(all),
        Err(_) => {
            let mut all = Vec::new();
            for table in tables(conn, schema)? {
                let mut stmt = conn
                    .prepare(
                        "SELECT name, type, \"notnull\", dflt_value, pk \
                         FROM pragma_table_info(?1, ?2) ORDER BY cid",
                    )
                    .map_err(error)?;
                let columns = stmt
                    .query_map(params![table.table.name, schema], |r| brief(r, 0))
                    .and_then(|rows| rows.collect::<rusqlite::Result<Vec<_>>>());
                if let Ok(columns) = columns {
                    all.push((table.table, columns));
                }
            }
            Ok(all)
        }
    }
}

/// Every table's foreign keys in `schema`, in one query (`pragma_table_list` ⋈
/// `pragma_foreign_key_list`); where that fails (an old SQLite), table by table. A key
/// naming no column (`REFERENCES t`) keeps its references empty: the target's primary key.
pub fn catalog_keys(conn: &Connection, schema: &str) -> Result<Vec<TableKeys>, DbError> {
    const BULK: &str = "SELECT m.name, f.id, f.\"table\", f.\"from\", f.\"to\", f.on_update, \
         f.on_delete FROM pragma_table_list AS m JOIN pragma_foreign_key_list(m.name, m.schema) AS f \
         WHERE m.schema = ?1 AND m.type = 'table' ORDER BY m.name COLLATE NOCASE, f.id, f.seq";
    let bulk = || -> rusqlite::Result<Vec<TableKeys>> {
        let mut stmt = conn.prepare(BULK)?;
        let mut rows = stmt.query(params![schema])?;
        let mut all: Vec<(TableRef, Vec<(i64, ForeignKey)>)> = Vec::new();
        while let Some(r) = rows.next()? {
            let table = table_ref(schema, &r.get::<_, String>(0)?);
            let id: i64 = r.get(1)?;
            if all.last().is_none_or(|(t, _)| *t != table) {
                all.push((table, Vec::new()));
            }
            let Some((_, keys)) = all.last_mut() else { continue };
            if keys.last().is_none_or(|(k, _)| *k != id) {
                keys.push((
                    id,
                    ForeignKey {
                        name: None,
                        columns: Vec::new(),
                        table: table_ref(schema, &r.get::<_, String>(2)?),
                        references: Vec::new(),
                        on_update: fk_action(&r.get::<_, String>(5)?),
                        on_delete: fk_action(&r.get::<_, String>(6)?),
                    },
                ));
            }
            if let Some((_, key)) = keys.last_mut() {
                key.columns.push(r.get(3)?);
                if let Some(to) = r.get::<_, Option<String>>(4)? {
                    key.references.push(to);
                }
            }
        }
        Ok(all
            .into_iter()
            .map(|(t, keys)| {
                let keys = keys
                    .into_iter()
                    .map(|(_, mut k)| {
                        if k.references.len() != k.columns.len() {
                            k.references.clear();
                        }
                        k
                    })
                    .collect();
                (t, keys)
            })
            .collect())
    };
    match bulk() {
        Ok(all) => Ok(all),
        Err(_) => {
            let mut all = Vec::new();
            for table in tables(conn, schema)? {
                if table.kind != TableKind::Table {
                    continue;
                }
                if let Ok(keys) = foreign_keys(conn, &table.table)
                    && !keys.is_empty()
                {
                    all.push((table.table, keys));
                }
            }
            Ok(all)
        }
    }
}

/// A `pragma_table_info` row from column `at` on (name, type, notnull, default, pk).
fn brief(r: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<ColumnBrief> {
    let pk: i64 = r.get(at + 4)?;
    Ok(ColumnBrief {
        name: r.get(at)?,
        type_name: r.get::<_, Option<String>>(at + 1)?.unwrap_or_default(),
        nullable: r.get::<_, i64>(at + 2)? == 0,
        default: r.get(at + 3)?,
        comment: None,
        key_position: u16::try_from(pk).ok().filter(|p| *p > 0),
        values: None,
    })
}

/// The functions this SQLite has (`pragma_function_list`, 3.30+): each name and arity once
/// (it lists one per text encoding), the built-in ones said so.
pub fn routines(conn: &Connection) -> Result<Vec<Routine>, DbError> {
    if rusqlite::version_number() < 3_030_000 {
        return Err(DbError::Unsupported("listing functions before SQLite 3.30".to_owned()));
    }
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT name, builtin, type, narg FROM pragma_function_list \
             ORDER BY name, narg",
        )
        .map_err(error)?;
    let rows = stmt
        .query_map([], |r| {
            let kind = match r.get::<_, String>(2)?.as_str() {
                "a" => RoutineKind::Aggregate,
                "w" => RoutineKind::Window,
                _ => RoutineKind::Function,
            };
            Ok(Routine {
                schema: None,
                name: r.get(0)?,
                arguments: String::new(),
                result: None,
                kind,
                arity: u16::try_from(r.get::<_, i64>(3)?).ok(),
                builtin: r.get::<_, i64>(1)? != 0,
            })
        })
        .map_err(error)?;
    let mut routines: Vec<Routine> = rows.collect::<Result<_, _>>().map_err(error)?;
    routines.dedup_by(|a, b| a.name == b.name && a.arity == b.arity);
    Ok(routines)
}

/// The row counts `ANALYZE` left in `schema`'s `sqlite_stat1` (by table, lowercase): the
/// first number of a table's statistics is its rows. None without it.
pub(crate) fn estimates(conn: &Connection, schema: &str) -> Result<HashMap<String, u64>, DbError> {
    let analyzed: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM pragma_table_list WHERE schema = ?1 AND name = 'sqlite_stat1'",
            params![schema],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    let mut estimates = HashMap::new();
    if analyzed.is_none() {
        return Ok(estimates);
    }
    let sql = format!("SELECT tbl, stat FROM {}.sqlite_stat1", quote(schema));
    let mut stmt = conn.prepare(&sql).map_err(error)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))
        .map_err(error)?;
    for row in rows {
        let (table, stat) = row.map_err(error)?;
        let Some(rows) = stat.and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok()) else {
            continue;
        };
        let entry = estimates.entry(table.to_ascii_lowercase()).or_insert(0);
        *entry = (*entry).max(rows);
    }
    Ok(estimates)
}

/// `name` as an SQL identifier (double quotes, its own doubled).
fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// What `sqlite_schema` keeps of `table`: its kind and the SQL that made it.
fn definition(conn: &Connection, table: &TableRef) -> Result<(TableKind, String), DbError> {
    let sql = format!(
        "SELECT type, sql FROM {}.sqlite_schema WHERE name = ?1 COLLATE NOCASE \
         AND type IN ('table', 'view')",
        quote(schema_of(table))
    );
    let found: Option<(String, Option<String>)> = conn
        .query_row(&sql, params![table.name], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(error)?;
    match found {
        Some((kind, sql)) => {
            let kind = if kind == "view" { TableKind::View } else { TableKind::Table };
            Ok((kind, sql.unwrap_or_default()))
        }
        None => Err(DbError::Query(format!("no such table: {table}"))),
    }
}

#[cfg(test)]
#[path = "../tests/unit/catalog.rs"]
mod tests;
