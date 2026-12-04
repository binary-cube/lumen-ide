//! SQLite's dialect, and the rebuild of a table for the changes its `ALTER TABLE` can't make
//! (a column's type, nullability or default; dropping a column that's in a key, an index or
//! a foreign key; adding one it refuses): the 12 steps of SQLite's own procedure
//! (<https://sqlite.org/lang_altertable.html#otheralter>), as statements.
//!
//! Columns renamed along a rebuild keep their old names while the table is rebuilt (its
//! indexes, triggers and views made again as they were written) and are renamed last, by
//! `ALTER TABLE … RENAME COLUMN`: SQLite rewrites whatever names them. What names a column
//! dropped can't be made again: it's left out, and said ([`Stale`]) for the user to confirm.

mod rebuild;
pub use rebuild::*;
mod tokens;
use crate::dialect::{
    Dialect, check_expression, check_type, standard_create_table, standard_default,
    standard_literal, standard_schema,
};
use crate::sql::Flavor;
use crate::{
    ColumnDef, ColumnInfo, DbError, DefaultValue, ForeignKey, IndexInfo, KeyKind, SchemaChange,
    SchemaObject, Structure, TableDef, TableRef, Value,
};
pub use tokens::*;

/// SQLite: booleans are 0 / 1, rows have a `rowid`, transactions take the write lock at
/// once (`BEGIN IMMEDIATE`: no deadlock between two writers).
#[derive(Debug, Clone, Copy, Default)]
pub struct Sqlite;

impl Dialect for Sqlite {
    fn name(&self) -> &'static str {
        "sqlite"
    }

    fn flavor(&self) -> Flavor {
        Flavor::Sqlite
    }

    fn literal(&self, value: &Value) -> Result<String, DbError> {
        match value {
            Value::Bool(b) => Ok(if *b { "1" } else { "0" }.to_owned()),
            v => standard_literal(v),
        }
    }

    fn row_id(&self) -> Option<&'static str> {
        Some("rowid")
    }

    fn type_name(&self, declared: &str) -> Result<String, DbError> {
        // A column may have no type (it holds anything): written without one.
        if declared.trim().is_empty() { Ok(String::new()) } else { check_type(declared) }
    }

    fn auto_increment(&self) -> &'static str {
        "PRIMARY KEY AUTOINCREMENT"
    }

    fn type_suggestions(&self) -> &'static [&'static str] {
        // Its five affinities first, then the names it reads by them.
        &[
            "INTEGER",
            "TEXT",
            "REAL",
            "NUMERIC",
            "BLOB",
            "BOOLEAN",
            "VARCHAR(255)",
            "DATE",
            "DATETIME",
            "TIMESTAMP",
            "DECIMAL(10, 2)",
            "JSON",
        ]
    }

    fn collations(&self) -> &'static [&'static str] {
        &["BINARY", "NOCASE", "RTRIM"]
    }

    fn default_value(&self, default: &DefaultValue) -> Result<String, DbError> {
        match default {
            // Any expression, in parentheses (literals too: always valid).
            DefaultValue::Expression(e) => Ok(format!("({})", check_expression(e)?)),
            d => standard_default(self, d),
        }
    }

    /// `RETURNING` the primary key's columns, or the row id (by the name no column hides).
    fn returning(&self, key: &KeyKind, row_id: Option<&str>) -> Result<Option<String>, DbError> {
        Ok(match (key, row_id) {
            (KeyKind::Primary(columns), _) => {
                let list = self.name_list(columns)?;
                Some(format!(" RETURNING {}", &list[1..list.len() - 1]))
            }
            (KeyKind::RowId, Some(row_id)) => Some(format!(" RETURNING {row_id}")),
            _ => None,
        })
    }

    fn create_table(&self, def: &TableDef) -> Result<String, DbError> {
        // An auto-incremented column is the primary key, written on it (`INTEGER PRIMARY KEY
        // AUTOINCREMENT`): the table's own clause would be a second one.
        let numbered: Vec<&ColumnDef> = def.columns.iter().filter(|c| c.auto_increment).collect();
        let primary_key = match numbered.as_slice() {
            [] => def.primary_key.clone(),
            [c] if def.primary_key.is_empty()
                || (def.primary_key.len() == 1 && def.primary_key[0] == c.name) =>
            {
                if !c.declared_type.trim().eq_ignore_ascii_case("integer") {
                    return Err(DbError::Unsupported(format!(
                        "an auto-incremented column of type `{}` (SQLite numbers only INTEGER)",
                        c.declared_type
                    )));
                }
                if def.without_rowid {
                    return Err(DbError::Unsupported(
                        "auto-increment in a table without row ids".to_owned(),
                    ));
                }
                Vec::new()
            }
            _ => {
                return Err(DbError::Unsupported(
                    "auto-increment on a column that isn't the whole primary key".to_owned(),
                ));
            }
        };
        if def.without_rowid && primary_key.is_empty() {
            return Err(DbError::Unsupported(
                "a table without row ids and without a primary key".to_owned(),
            ));
        }
        let mut sql = standard_create_table(self, &TableDef { primary_key, ..def.clone() })?;
        if def.without_rowid {
            sql.push_str(" WITHOUT ROWID");
        }
        Ok(sql)
    }

    fn create_index(&self, table: &TableRef, index: &IndexInfo) -> Result<String, DbError> {
        Ok(format!(
            "CREATE {}INDEX {} ON {} {}{}",
            if index.unique { "UNIQUE " } else { "" },
            // The schema (an attached database) goes on the index; its table is unqualified.
            self.index_name(table, &index.name)?,
            self.quote_identifier(&table.name)?,
            self.index_columns(index)?,
            self.index_predicate(index)?
        ))
    }

    fn schema(&self, change: &SchemaChange) -> Result<Vec<String>, DbError> {
        match change {
            SchemaChange::AlterColumn { .. }
            | SchemaChange::AddForeignKey { .. }
            | SchemaChange::DropForeignKey { .. }
            | SchemaChange::MoveColumn { .. } => Err(DbError::Unsupported(
                "SQLite changes a column, a foreign key or the columns' order only by rebuilding \
                 its table"
                    .to_owned(),
            )),
            c => standard_schema(self, c),
        }
    }

    fn begin(&self) -> &'static str {
        "BEGIN IMMEDIATE"
    }

    fn needs_rebuild(&self, change: &SchemaChange, table: &Structure) -> bool {
        needs_rebuild(change, table)
    }

    fn simplified(&self, change: &SchemaChange, table: &Structure) -> SchemaChange {
        simplified(change, table)
    }
}

/// A SQLite table, as a rebuild needs it: its structure, its `CHECK` constraints (their
/// expressions, from its definition), and what goes with it as its own SQL (from
/// `sqlite_schema`): its triggers, its indexes made on expressions or with a `WHERE`
/// (their columns alone would lose what they index), and the views naming it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqliteTable {
    pub structure: Structure,
    pub checks: Vec<String>,
    pub triggers: Vec<SchemaObject>,
    /// The indexes made again from their own SQL (not in the structure's indexes).
    pub written_indexes: Vec<SchemaObject>,
    pub views: Vec<SchemaObject>,
}

#[cfg(test)]
#[path = "../tests/unit/sqlite.rs"]
mod tests;
