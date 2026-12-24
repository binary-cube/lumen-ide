//! The keywords: which fit each place of a statement and each engine, the reserved words
//! a name is quoted for.

use crate::sql::scope::KeywordPlace;
use crate::sql::{Clause, Flavor};

/// Words a name can't be written as (the engines' reserved ones, common to them).
pub(super) const RESERVED: &[&str] = &[
    "all",
    "and",
    "any",
    "as",
    "asc",
    "between",
    "by",
    "case",
    "check",
    "collate",
    "column",
    "constraint",
    "create",
    "cross",
    "default",
    "delete",
    "desc",
    "distinct",
    "do",
    "drop",
    "else",
    "end",
    "except",
    "exists",
    "false",
    "fetch",
    "for",
    "foreign",
    "from",
    "full",
    "grant",
    "group",
    "having",
    "if",
    "in",
    "index",
    "inner",
    "insert",
    "intersect",
    "into",
    "is",
    "join",
    "key",
    "left",
    "like",
    "limit",
    "natural",
    "not",
    "null",
    "offset",
    "on",
    "or",
    "order",
    "outer",
    "primary",
    "references",
    "right",
    "select",
    "set",
    "table",
    "then",
    "to",
    "true",
    "union",
    "unique",
    "update",
    "user",
    "using",
    "values",
    "when",
    "where",
    "with",
];

/// Which engines a word or a function is theirs: all, SQLite's, PostgreSQL's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Of {
    All,
    Sqlite,
    Postgres,
    /// Not SQLite's.
    NotSqlite,
    /// MySQL's / MariaDB's.
    MySql,
}

pub(super) fn fits_flavor(of: Of, flavor: Flavor) -> bool {
    match of {
        Of::All => true,
        Of::Sqlite => matches!(flavor, Flavor::Sqlite | Flavor::Generic),
        Of::Postgres => matches!(flavor, Flavor::Postgres { .. } | Flavor::Generic),
        Of::NotSqlite => flavor != Flavor::Sqlite,
        Of::MySql => matches!(flavor, Flavor::MySql | Flavor::Generic),
    }
}

/// Whether a keyword is `flavor`'s.
pub(super) fn fits(word: &str, flavor: Flavor) -> bool {
    const PG_ONLY: &[&str] = &[
        "ILIKE",
        "FULL JOIN",
        "LATERAL",
        "DISTINCT ON",
        "FETCH FIRST",
        "FOR UPDATE",
        "FOR SHARE",
        "TRUNCATE",
        "SHOW",
        "MERGE INTO",
        "COPY",
        "SIMILAR TO",
        "NULLS FIRST",
        "NULLS LAST",
        "ANALYZE",
    ];
    const SQLITE_ONLY: &[&str] = &[
        "PRAGMA",
        "GLOB",
        "REPLACE INTO",
        "INSERT OR REPLACE INTO",
        "INSERT OR IGNORE INTO",
        "ATTACH DATABASE",
        "INDEXED BY",
    ];
    match flavor {
        Flavor::Sqlite => {
            !PG_ONLY.contains(&word)
                || matches!(word, "NULLS FIRST" | "NULLS LAST" | "ANALYZE" | "FULL JOIN")
        }
        Flavor::Postgres { .. } => !SQLITE_ONLY.contains(&word),
        _ => true,
    }
}

/// The words fitting `place`.
pub(super) fn keywords_for(
    place: KeywordPlace,
    flavor: Flavor,
    clause: Clause,
) -> &'static [&'static str] {
    let _ = flavor;
    match place {
        KeywordPlace::Start => START,
        KeywordPlace::AfterCte => &["SELECT", "INSERT INTO", "UPDATE", "DELETE FROM", "MERGE INTO"],
        KeywordPlace::AfterSelectItem => AFTER_SELECT_ITEM,
        KeywordPlace::AfterTable { join: true } => AFTER_JOINED_TABLE,
        KeywordPlace::AfterTable { join: false } => AFTER_TABLE,
        KeywordPlace::JoinWord => &["JOIN", "OUTER JOIN"],
        KeywordPlace::AfterCondition(Clause::On) => AFTER_JOIN_CONDITION,
        KeywordPlace::AfterCondition(Clause::Having) => AFTER_HAVING,
        KeywordPlace::AfterCondition(_) => AFTER_CONDITION,
        KeywordPlace::AfterGroupItem => {
            &["HAVING", "ORDER BY", "LIMIT", "WINDOW", "UNION", "COLLATE"]
        }
        KeywordPlace::AfterOrderItem => AFTER_ORDER_ITEM,
        KeywordPlace::By => &["BY"],
        KeywordPlace::Into => &["INTO"],
        KeywordPlace::From => &["FROM"],
        KeywordPlace::AfterInsertTarget => &["VALUES", "SELECT", "DEFAULT VALUES", "WITH", "AS"],
        KeywordPlace::AfterValues => &["ON CONFLICT", "RETURNING", "DO NOTHING", "DO UPDATE SET"],
        KeywordPlace::SetOperation => &["SELECT", "ALL", "DISTINCT", "VALUES"],
        KeywordPlace::AfterUpdateTarget => &["SET", "AS"],
        KeywordPlace::AfterSet => &["WHERE", "FROM", "RETURNING"],
        KeywordPlace::Other => match clause {
            Clause::Ddl => IN_DEFINITION,
            _ => &["WHERE", "AND", "OR", "AS", "ON", "WHEN", "THEN", "ELSE", "END"],
        },
    }
}

/// The words of an expression (with the columns).
pub(super) const EXPRESSION_WORDS: &[&str] = &[
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "END",
    "NOT",
    "NULL",
    "TRUE",
    "FALSE",
    "EXISTS",
    "DISTINCT",
    "CAST()",
    "CURRENT_DATE",
    "CURRENT_TIMESTAMP",
    "INTERVAL",
];

/// The words of a value.
pub(super) const VALUE_WORDS: &[&str] =
    &["NULL", "DEFAULT", "TRUE", "FALSE", "CURRENT_DATE", "CURRENT_TIME", "CURRENT_TIMESTAMP"];

/// A statement's first words.
const START: &[&str] = &[
    "SELECT",
    "WITH",
    "INSERT INTO",
    "UPDATE",
    "DELETE FROM",
    "VALUES",
    "CREATE TABLE",
    "CREATE INDEX",
    "CREATE VIEW",
    "ALTER TABLE",
    "DROP TABLE",
    "TRUNCATE",
    "EXPLAIN",
    "BEGIN",
    "COMMIT",
    "ROLLBACK",
    "MERGE INTO",
    "REPLACE INTO",
    "INSERT OR REPLACE INTO",
    "PRAGMA",
    "SHOW",
    "SET",
    "ANALYZE",
    "VACUUM",
    "ATTACH DATABASE",
    "COPY",
];

/// After a selected item.
const AFTER_SELECT_ITEM: &[&str] = &[
    "FROM",
    "AS",
    "AND",
    "OR",
    "IS NULL",
    "IS NOT NULL",
    "IN",
    "LIKE",
    "BETWEEN",
    "OVER",
    "FILTER",
    "INTO",
    "UNION",
    "UNION ALL",
    "ORDER BY",
    "LIMIT",
    "COLLATE",
];

/// After a joined table.
const AFTER_JOINED_TABLE: &[&str] = &[
    "ON",
    "USING",
    "AS",
    "WHERE",
    "JOIN",
    "INNER JOIN",
    "LEFT JOIN",
    "RIGHT JOIN",
    "FULL JOIN",
    "CROSS JOIN",
    "GROUP BY",
    "ORDER BY",
    "LIMIT",
];

/// After a table in `FROM`.
const AFTER_TABLE: &[&str] = &[
    "WHERE",
    "JOIN",
    "INNER JOIN",
    "LEFT JOIN",
    "RIGHT JOIN",
    "FULL JOIN",
    "CROSS JOIN",
    "NATURAL JOIN",
    "LEFT OUTER JOIN",
    "GROUP BY",
    "HAVING",
    "ORDER BY",
    "LIMIT",
    "OFFSET",
    "UNION",
    "UNION ALL",
    "INTERSECT",
    "EXCEPT",
    "AS",
    "WINDOW",
    "FOR UPDATE",
    "RETURNING",
    "SET",
    "USING",
    "INDEXED BY",
    "TABLESAMPLE",
];

/// After a join's condition.
const AFTER_JOIN_CONDITION: &[&str] = &[
    "AND",
    "OR",
    "NOT",
    "IS NULL",
    "IS NOT NULL",
    "IN",
    "LIKE",
    "BETWEEN",
    "JOIN",
    "LEFT JOIN",
    "INNER JOIN",
    "WHERE",
    "GROUP BY",
    "ORDER BY",
    "LIMIT",
];

/// After `HAVING`'s condition.
const AFTER_HAVING: &[&str] = &[
    "AND",
    "OR",
    "NOT",
    "IS NULL",
    "IS NOT NULL",
    "IN",
    "BETWEEN",
    "ORDER BY",
    "LIMIT",
    "UNION",
    "WINDOW",
];

/// After a condition (`WHERE` and the like).
const AFTER_CONDITION: &[&str] = &[
    "AND",
    "OR",
    "NOT",
    "IS NULL",
    "IS NOT NULL",
    "IN",
    "LIKE",
    "ILIKE",
    "GLOB",
    "BETWEEN",
    "EXISTS",
    "SIMILAR TO",
    "ESCAPE",
    "COLLATE",
    "GROUP BY",
    "HAVING",
    "ORDER BY",
    "LIMIT",
    "OFFSET",
    "UNION",
    "UNION ALL",
    "RETURNING",
    "FOR UPDATE",
];

/// After an `ORDER BY` item.
const AFTER_ORDER_ITEM: &[&str] = &[
    "ASC",
    "DESC",
    "NULLS FIRST",
    "NULLS LAST",
    "LIMIT",
    "OFFSET",
    "COLLATE",
    "FETCH FIRST",
    "FOR UPDATE",
];

/// Inside a definition (`CREATE`, `ALTER`).
const IN_DEFINITION: &[&str] = &[
    "TABLE",
    "INDEX",
    "VIEW",
    "IF EXISTS",
    "IF NOT EXISTS",
    "ADD COLUMN",
    "DROP COLUMN",
    "RENAME TO",
    "RENAME COLUMN",
    "PRIMARY KEY",
    "REFERENCES",
    "NOT NULL",
    "DEFAULT",
    "UNIQUE",
    "CHECK",
    "ON DELETE CASCADE",
    "CONSTRAINT",
    "FOREIGN KEY",
];
