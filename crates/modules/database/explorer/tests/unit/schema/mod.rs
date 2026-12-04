//! A CSV file's changes in words.

use super::*;
use database::{ColumnDef, DefaultValue, TableRef};

#[test]
fn a_file_s_changes_are_summed_up_one_line_each() {
    let t = TableRef::new("people");
    let lines = summary(&[
        SchemaChange::AddColumn { table: t.clone(), column: ColumnDef::new("city", "") },
        SchemaChange::AddColumn {
            table: t.clone(),
            column: ColumnDef::new("team", "")
                .default(DefaultValue::Value(Value::Text("red".into()))),
        },
        SchemaChange::RenameColumn { table: t.clone(), from: "a".into(), to: "b".into() },
        SchemaChange::DropColumn { table: t.clone(), column: "c".into() },
        SchemaChange::MoveColumn { table: t, column: "d".into(), to: 0 },
    ]);
    assert_eq!(lines.len(), 5);
    assert!(lines[1].contains("red"));
    assert!(lines.iter().all(|l| !l.starts_with("schema.")), "{lines:?}");
}
