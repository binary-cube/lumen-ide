//! A small in-memory driver for the tests (feature `toy`): it writes no SQL, so the editor
//! sends it the changes as they are, and it plans its own statements for column changes
//! (shown, then run by the editor through `execute`). Tables: `users` (a key, three
//! rows), `slow` (reading it waits until it's cancelled), `crash` (reading it ends the
//! driver, as a crash would). It wants the password [`PASSWORD`], and — as a careless
//! driver might — prints what it's given on its error output.
//!
//! Its console (protocol 2) runs a few statements of its own: `SELECT * | a, b FROM t`
//! (an unknown table or column refused with its place and SQLSTATE), `SERIES n` (`n` rows
//! made as they're read, cancelled between any two), `WAIT` (until cancelled), `NOTICE
//! text`, `BEGIN` / `COMMIT` / `ROLLBACK`; with cursors, a plan, one schema (`main`). Its
//! profiles (protocol 3) are a scan with times, I/O, an extra of each type and a key the
//! editor doesn't know; its tables' statistics, their rows.

mod session;
use kernel::sync::Locked;
use session::*;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use database::sql::EnginePosition;
use database::transaction::{Script, Step};
use database::{
    Applied, Cancel, Capabilities, Change, ChangeSet, Column, ColumnInfo, ConsoleCaps, CursorToken,
    DbError, Driver, Expect, ExplainKinds, Filter, Flow, Isolation, Isolations, Kind, Language,
    Node, Notice, Outcome, Page, Place, PlanNode, Routine, RowKey, RowSink, RunOptions, RunOutcome,
    SchemaChange, SchemaChanges, SchemaSwitch, Secret, Session, Sorting, SqlError, Structure,
    TableInfo, TableKind, TableRef, Target, TxOptions, Value, eval,
};

use crate::dto;

/// The password it wants.
pub const PASSWORD: &str = "toy-secret";

/// What it says of itself (its manifest's `[driver]`).
pub fn description() -> dto::Description {
    dto::Description {
        id: "toy".to_owned(),
        name: "Toy".to_owned(),
        version: "1.0".to_owned(),
        kind: dto::Kind::Relational,
        default_port: Some(7),
        sql: dto::Sql::None,
        capabilities: capabilities().into(),
        value_editors: vec![dto::ValueEditor {
            id: "toy-mood".to_owned(),
            classes: Vec::new(),
            types: vec!["mood".to_owned()],
            format: dto::ValueFormat::Choice(vec!["happy".to_owned(), "sad".to_owned()]),
            large: false,
            priority: 5,
        }],
        ..dto::Description::default()
    }
}

fn capabilities() -> Capabilities {
    Capabilities {
        transactions: true,
        edit_rows: true,
        schema_changes: SchemaChanges {
            tables: true,
            columns: true,
            renames: true,
            ..SchemaChanges::default()
        },
        cancel: true,
        sorting: Sorting::Any,
        console: Some(CONSOLE),
        ..Capabilities::default()
    }
}

/// What its console does.
pub const CONSOLE: ConsoleCaps = ConsoleCaps {
    cursors: true,
    explain: ExplainKinds { plan: true, analyze: true },
    isolation: Isolations::of(&[Isolation::Serializable]),
    read_only: false,
    switch_schema: SchemaSwitch::Statement,
    databases: true,
    error_positions: true,
    notices: true,
    limited: false,
    profile: database::ProfileCaps {
        estimated: true,
        actual: true,
        node_timing: true,
        buffers: true,
        table_stats: true,
        undo_writes: true,
        ..database::ProfileCaps::NONE
    },
};

/// Where a statement's rows come from, read as they're asked for.
#[derive(Debug)]
enum Source {
    Rows(VecDeque<Vec<Value>>),
    /// `SERIES`: `next` up to `end`, made one at a time.
    Series {
        next: i64,
        end: i64,
    },
    /// `WAIT`: none, until cancelled.
    Wait,
}

impl Source {
    fn next(&mut self, cancel: &Cancel) -> Result<Option<Vec<Value>>, DbError> {
        match self {
            Source::Rows(rows) => Ok(rows.pop_front()),
            Source::Series { next, end } => {
                if cancel.is_cancelled() {
                    return Err(DbError::Cancelled);
                }
                if next > end {
                    return Ok(None);
                }
                let n = *next;
                *next += 1;
                Ok(Some(vec![Value::Int(n), Value::Text(format!("n{n}"))]))
            }
            Source::Wait => {
                let started = Instant::now();
                while !cancel.is_cancelled() && started.elapsed() < Duration::from_secs(30) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(DbError::Cancelled)
            }
        }
    }
}

/// A result kept for `fetch`: its columns, the row read past the last page, the rest.
#[derive(Debug)]
struct Cursor {
    columns: Vec<Column>,
    peeked: Option<Vec<Value>>,
    source: Source,
}

/// What one of its statements gives.
enum Answer {
    Rows(Vec<Column>, Source),
    Notice(String),
}

/// Where a statement is refused: its text, and the token at whose first place it is.
struct At<'a> {
    sql: &'a str,
    token: &'a str,
}

/// A refusal of `sql` at `token` (its first place), as an engine would say it.
fn refused(At { sql, token }: At<'_>, (code, message): (&str, String)) -> DbError {
    let at = sql.find(token).map_or(1, |byte| sql[..byte].chars().count() + 1);
    DbError::sql(SqlError {
        sqlstate: Some(code.to_owned()),
        position: Some(EnginePosition::Character(at)),
        hint: (code == "42601").then(|| "the toy knows SELECT, SERIES, WAIT and NOTICE".to_owned()),
        ..SqlError::new(message)
    })
}

#[derive(Debug, Clone)]
struct Table {
    name: String,
    /// Names and types; the first is the key (`id`).
    columns: Vec<(String, String)>,
    rows: Vec<Vec<Value>>,
    next: i64,
}

#[derive(Debug, Clone)]
struct Db {
    tables: Vec<Table>,
}

impl Db {
    fn new() -> Self {
        let users = Table {
            name: "users".to_owned(),
            columns: vec![
                ("id".to_owned(), "INTEGER".to_owned()),
                ("name".to_owned(), "TEXT".to_owned()),
                ("score".to_owned(), "INTEGER".to_owned()),
            ],
            rows: [("ana", 10), ("bob", 20), ("cid", 30)]
                .iter()
                .enumerate()
                .map(|(i, (name, score))| {
                    vec![
                        Value::Int(i as i64 + 1),
                        Value::Text((*name).to_owned()),
                        Value::Int(*score),
                    ]
                })
                .collect(),
            next: 4,
        };
        let one = |name: &str| Table {
            name: name.to_owned(),
            columns: vec![("id".to_owned(), "INTEGER".to_owned())],
            rows: vec![vec![Value::Int(1)]],
            next: 2,
        };
        Self { tables: vec![users, one("slow"), one("crash")] }
    }

    fn table(&self, name: &str) -> Result<&Table, DbError> {
        self.tables
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| DbError::Query(format!("no table {name}")))
    }

    fn table_mut(&mut self, name: &str) -> Result<&mut Table, DbError> {
        self.tables
            .iter_mut()
            .find(|t| t.name == name)
            .ok_or_else(|| DbError::Query(format!("no table {name}")))
    }
}

impl Table {
    fn at(&self, column: &str) -> Option<usize> {
        self.columns.iter().position(|(c, _)| c == column)
    }

    fn row_of(&self, key: &RowKey) -> Option<usize> {
        let RowKey::Primary(values) = key else { return None };
        let (_, id) = values.first()?;
        self.rows.iter().position(|r| r.first() == Some(id))
    }

    fn structure(&self) -> Structure {
        let columns = self
            .columns
            .iter()
            .enumerate()
            .map(|(i, (name, ty))| {
                let mut column = ColumnInfo::new(name, ty);
                if i == 0 {
                    column.in_key = true;
                    column.key_position = Some(1);
                    column.nullable = false;
                    column.auto_increment = true;
                }
                column
            })
            .collect();
        Structure { table: TableRef::new(&self.name), columns, ..Structure::default() }
    }

    fn kept(&self, filter: Option<&Filter>) -> Vec<&Vec<Value>> {
        self.rows
            .iter()
            .filter(|row| {
                filter.is_none_or(|f| {
                    eval::matches(f, &|c| self.at(c).and_then(|at| row.get(at).cloned()))
                })
            })
            .collect()
    }

    fn change(&mut self, change: &SchemaChange) -> Result<(), DbError> {
        match change {
            SchemaChange::AddColumn { column, .. } => {
                self.columns.push((column.name.clone(), column.declared_type.clone()));
                for row in &mut self.rows {
                    row.push(Value::Null);
                }
            }
            SchemaChange::DropColumn { column, .. } => {
                let at = self.at(column).ok_or_else(|| DbError::Query(format!("no {column}")))?;
                self.columns.remove(at);
                for row in &mut self.rows {
                    row.remove(at);
                }
            }
            SchemaChange::RenameColumn { from, to, .. } => {
                let at = self.at(from).ok_or_else(|| DbError::Query(format!("no {from}")))?;
                self.columns[at].0.clone_from(to);
            }
            other => return Err(DbError::Unsupported(format!("{other:?}"))),
        }
        Ok(())
    }
}

/// The driver: one database in memory, shared by its sessions.
#[derive(Debug, Clone)]
pub struct Toy {
    // shared with workers: the test driver's one database, shared by its sessions.
    db: Arc<Mutex<Db>>,
}

impl Default for Toy {
    fn default() -> Self {
        Self { db: Arc::new(Mutex::new(Db::new())) }
    }
}

impl Driver for Toy {
    fn kind(&self) -> Kind {
        Kind::Relational
    }

    fn language(&self) -> Language {
        Language::Sql
    }

    fn capabilities(&self) -> Capabilities {
        capabilities()
    }

    fn connect(&self, target: &Target, secret: &Secret) -> Result<Box<dyn Session>, DbError> {
        // A careless driver: what it's given, on its error output.
        eprintln!("toy: connecting as {} with {}", target.user, secret.expose());
        if secret.expose() != PASSWORD {
            return Err(DbError::Auth("wrong password".to_owned()));
        }
        Ok(Box::new(ToySession {
            db: Arc::clone(&self.db),
            before: None,
            cursors: HashMap::new(),
            next_cursor: 1,
            schema: "main".to_owned(),
        }))
    }
}
