//! What the form makes: a draft of the change, the table's definition, the catalog's SQL.

use super::*;

impl Form {
    /// The SQL for a catalog change (CREATE DATABASE / CREATE SCHEMA), through the dialect.
    pub fn catalog_sql(&self) -> Result<String, String> {
        let name = self.table_name.text().trim().to_owned();
        if name.is_empty() {
            return Err(t(match self.kind {
                Kind::CreateDatabase => "schema.invalid_database_name",
                _ => "schema.invalid_schema_name",
            }));
        }
        let dialect = self.ctx.dialect.as_ref().ok_or_else(|| t("schema.invalid_no_table"))?;
        let sql = match self.kind {
            Kind::CreateDatabase => dialect.create_database(&name),
            Kind::CreateSchema => dialect.create_schema(&name),
            _ => return Err(String::new()),
        };
        sql.map_err(|e| crate::grid_source::message(&e))
    }

    pub(super) fn draft(&self) -> Result<Vec<SchemaChange>, String> {
        Ok(match &self.kind {
            Kind::CreateTable => vec![SchemaChange::CreateTable(self.table_def()?)],
            Kind::RenameTable => vec![self.rename_table()?],
            Kind::DropTable => vec![SchemaChange::DropTable { table: self.acted_on()? }],
            Kind::AddColumn => {
                let table = self.acted_on()?;
                let row = self.columns.first().ok_or_else(|| t("schema.invalid_column_name"))?;
                let column = row.definition()?;
                if self.column_taken(&column.name, None) {
                    return Err(tr!("schema.invalid_column_taken", name = column.name.as_str()));
                }
                vec![SchemaChange::AddColumn { table, column }]
            }
            Kind::AlterColumn(old) => vec![self.alter_column(old)?],
            Kind::DropColumn(column) => {
                if self.ctx.columns().len() <= 1 {
                    return Err(t("schema.invalid_last_column"));
                }
                vec![SchemaChange::DropColumn { table: self.acted_on()?, column: column.clone() }]
            }
            Kind::MoveColumn(column) => {
                let now = self.ctx.columns().iter().position(|c| c.name == *column);
                if now == Some(self.position) {
                    return Err(t("schema.invalid_unchanged"));
                }
                vec![SchemaChange::MoveColumn {
                    table: self.acted_on()?,
                    column: column.clone(),
                    to: self.position,
                }]
            }
            Kind::CreateIndex => vec![self.create_index()?],
            Kind::DropIndex(name) => {
                vec![SchemaChange::DropIndex { table: self.acted_on()?, name: name.clone() }]
            }
            Kind::AddForeignKey => {
                let table = self.acted_on()?;
                let key = self.keys.first().ok_or_else(|| t("schema.invalid_key_target"))?.key()?;
                vec![SchemaChange::AddForeignKey { table, key }]
            }
            Kind::DropForeignKey(key) => {
                vec![SchemaChange::DropForeignKey { table: self.acted_on()?, key: key.clone() }]
            }
            Kind::CreateDatabase | Kind::CreateSchema => {
                self.catalog_sql()?;
                Vec::new()
            }
        })
    }

    /// A table renamed: to a name not empty, not its own, not another's.
    fn rename_table(&self) -> Result<SchemaChange, String> {
        let table = self.acted_on()?;
        let to = self.table_name.text().trim().to_owned();
        if to.is_empty() {
            return Err(t("schema.invalid_table_name"));
        }
        if to == table.name {
            return Err(t("schema.invalid_unchanged"));
        }
        if self.table_taken(&to) {
            return Err(tr!("schema.invalid_table_taken", name = to.as_str()));
        }
        Ok(SchemaChange::RenameTable { table, to })
    }

    /// A column changed: to a name no other has, something changed; only its name where
    /// that's all the source changes.
    fn alter_column(&self, old: &str) -> Result<SchemaChange, String> {
        let table = self.acted_on()?;
        let row = self.columns.first().ok_or_else(|| t("schema.invalid_column_name"))?;
        let to = row.definition()?;
        if to.name != *old && self.column_taken(&to.name, Some(old)) {
            return Err(tr!("schema.invalid_column_taken", name = to.name.as_str()));
        }
        let same = row.original.as_ref().is_some_and(|o| ColumnDef::from_info(o) == to);
        if same {
            return Err(t("schema.invalid_unchanged"));
        }
        // Only its name, where that's all the source changes.
        if !self.ctx.can.alter_columns || !self.ctx.sql() {
            return Ok(SchemaChange::RenameColumn { table, from: old.to_owned(), to: to.name });
        }
        Ok(SchemaChange::AlterColumn { table, column: old.to_owned(), to })
    }

    /// A new index: a name not taken, its columns (each its order), its condition checked.
    fn create_index(&self) -> Result<SchemaChange, String> {
        let table = self.acted_on()?;
        let name = self.index_name.text().trim().to_owned();
        if name.is_empty() {
            return Err(t("schema.invalid_index_name"));
        }
        let taken = self
            .ctx
            .structure
            .as_ref()
            .is_some_and(|s| s.indexes.iter().any(|i| i.name.eq_ignore_ascii_case(&name)));
        if taken {
            return Err(tr!("schema.invalid_index_taken", name = name.as_str()));
        }
        if self.index_columns.is_empty() {
            return Err(t("schema.invalid_index_columns"));
        }
        let predicate = self.predicate.text().trim();
        if !predicate.is_empty() && check_expression(predicate).is_err() {
            return Err(t("schema.invalid_where"));
        }
        let descending: Vec<bool> = self.index_columns.iter().map(|(_, d)| *d).collect();
        let index = IndexInfo {
            name,
            columns: self.index_columns.iter().map(|(c, _)| c.clone()).collect(),
            unique: self.unique,
            implicit: false,
            descending: if descending.contains(&true) { descending } else { Vec::new() },
            predicate: (!predicate.is_empty()).then(|| predicate.to_owned()),
        };
        Ok(SchemaChange::CreateIndex { table, index })
    }

    /// A new table, as typed (its blank rows left out).
    pub(super) fn table_def(&self) -> Result<TableDef, String> {
        let name = self.table_name.text().trim().to_owned();
        if name.is_empty() {
            return Err(t("schema.invalid_table_name"));
        }
        if self.table_taken(&name) {
            return Err(tr!("schema.invalid_table_taken", name = name.as_str()));
        }
        let rows: Vec<&ColumnRow> = self.columns.iter().filter(|c| !c.is_blank()).collect();
        if rows.is_empty() {
            return Err(t("schema.invalid_no_columns"));
        }
        let mut columns: Vec<ColumnDef> = Vec::new();
        for row in &rows {
            let column = row.definition()?;
            if columns.iter().any(|c| c.name.eq_ignore_ascii_case(&column.name)) {
                return Err(tr!("schema.invalid_column_taken", name = column.name.as_str()));
            }
            columns.push(column);
        }
        let primary_key: Vec<String> =
            rows.iter().filter(|r| r.primary).map(|r| r.name.text().trim().to_owned()).collect();
        if self.without_rowid && primary_key.is_empty() {
            return Err(t("schema.invalid_without_rowid"));
        }
        let uniques = rows
            .iter()
            .filter(|r| r.unique && !(r.primary && primary_key.len() == 1))
            .map(|r| vec![r.name.text().trim().to_owned()])
            .collect();
        let checks = rows
            .iter()
            .map(|r| r.check.text().trim().to_owned())
            .filter(|c| !c.is_empty())
            .collect();
        let names: Vec<&str> = columns.iter().map(|c| c.name.as_str()).collect();
        let mut foreign_keys = Vec::new();
        for row in &self.keys {
            let key = row.key()?;
            if let Some(missing) = key.columns.iter().find(|c| !names.contains(&c.as_str())) {
                return Err(tr!("schema.invalid_key_missing", column = missing.as_str()));
            }
            foreign_keys.push(key);
        }
        Ok(TableDef {
            table: TableRef { schema: self.ctx.schema.clone(), name },
            columns,
            primary_key,
            foreign_keys,
            uniques,
            checks,
            without_rowid: self.without_rowid,
        })
    }
}
