//! A result's rows edited: whether they may be, the changes kept and submitted, a refusal, a row read as it was.

use super::*;

impl ResultSource {
    /// What its source allows now (read-only, its driver editing rows or not).
    pub fn set_rights(&mut self, rights: Rights) {
        self.rights = rights;
    }

    /// The result as it's edited, once its table's structure says it can be.
    pub fn editable(&self) -> Option<&Arc<EditableResult>> {
        match &self.view.as_ref()?.editing {
            Editability::Ready(e) => Some(e),
            _ => None,
        }
    }

    pub fn edits(&self) -> &Edits {
        &self.edits
    }

    /// The pending changes as submitted (`None`: none, or it isn't edited).
    pub fn change_set(&self) -> Option<ChangeSet> {
        let editable = self.editable()?;
        let view = self.view.as_ref()?;
        let set =
            self.edits.change_set(editable.table.clone(), &editable.column_infos(&view.columns));
        (!set.is_empty()).then_some(set)
    }

    /// Its changes are being submitted.
    pub fn submitting(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.submitting)
    }

    /// How the last submit ended, once (applied: its changes are gone, the rows read again).
    pub fn take_submitted(&mut self) -> Option<Result<database::Applied, database::DbError>> {
        let outcome = self.runner.take_submitted(self.id)?;
        if outcome.is_ok() {
            self.edits.clear();
            self.edited.clear();
            self.wholes.clear();
            self.asked_whole = None;
        }
        Some(outcome)
    }

    /// The table and the result column a cell of `row` points to by a foreign key of its
    /// table, with the cell's value (`None`: not a key's column, or no value).
    pub fn reference(
        &self,
        row: u64,
        column: usize,
    ) -> Option<(database::TableRef, String, Value)> {
        let editable = self.editable()?;
        let name = &editable.column(column)?.name;
        let (table, target) = editable.structure.foreign_keys.iter().find_map(|k| {
            let at = k.columns.iter().position(|c| c == name)?;
            Some((k.table.clone(), k.references.get(at)?.clone()))
        })?;
        let value = self.whole_or_cell(row, column)?;
        (value != Value::Null).then_some((table, target, value))
    }

    /// Why its rows can't be edited, or `None`: they can.
    pub(super) fn refusal(&self) -> Option<String> {
        let Some(view) = &self.view else { return Some(i18n::t("console.result_gone")) };
        if self.rights.read_only {
            return Some(i18n::t("console.edit_ro_source"));
        }
        if !self.rights.edit_rows {
            return Some(i18n::t("database.ro_driver"));
        }
        if let Some(why) = &view.refused {
            return Some(refused_text(why));
        }
        if view.submitting {
            return Some(i18n::t("database.ro_submitting"));
        }
        match &view.editing {
            Editability::Ready(_) => None,
            Editability::Unknown | Editability::Reading => Some(i18n::t("console.edit_reading")),
            Editability::Refused(why) => Some(refused_text(why)),
            Editability::Failed(why) => Some(i18n::tr!("console.edit_failed", why = why.as_str())),
        }
    }

    /// Row `row`'s values as read (`None`: not here), and its place among the chunks.
    pub(super) fn read_row(&self, row: u64) -> Option<(u64, &[Value])> {
        let at = self.place(row)?;
        let view = self.view.as_ref()?;
        Some((at, row_in(&view.chunks, &view.starts, at)?))
    }

    /// The cell at the chunks' `at`, column `column`, is kept cut.
    pub(super) fn is_cut(&self, at: u64, column: usize) -> bool {
        let Some(view) = &self.view else { return false };
        view.cut_at.binary_search(&(at, column as u32)).is_ok()
    }

    /// A cell's value whole: the one read for a big cell, else as read (`None`: a big cell
    /// not read whole, or no row).
    pub(super) fn whole_or_cell(&self, row: u64, column: usize) -> Option<Value> {
        let (at, values) = self.read_row(row)?;
        if let Some(whole) = self.wholes.get(&(at, column)) {
            return Some((**whole).clone());
        }
        if self.is_cut(at, column) {
            return None;
        }
        values.get(column).cloned()
    }

    /// Row `row`'s key and its values as read, its big cells whole where they were read.
    pub(super) fn original(&self, row: u64) -> Option<(u64, RowKey, Vec<Value>)> {
        let editable = self.editable()?;
        let (at, values) = self.read_row(row)?;
        let key = editable.key_of(values)?;
        let original = values
            .iter()
            .enumerate()
            .map(|(c, v)| self.wholes.get(&(at, c)).map_or_else(|| v.clone(), |w| (**w).clone()))
            .collect();
        Some((at, key, original))
    }

    /// The key of the row at the chunks' `at`, when it has changes.
    pub(super) fn edited_key(&self, row: u64) -> Option<&RowKey> {
        if self.edited.is_empty() {
            return None;
        }
        self.edited.get(&self.place(row)?)
    }

    /// The rows read again (their places changed): the changed rows found again by key, the
    /// whole values let go.
    pub(super) fn rows_moved(&mut self) {
        self.wholes.clear();
        self.asked_whole = None;
        self.edited.clear();
        if self.edits.is_empty() {
            return;
        }
        let (Some(editable), Some(view)) = (self.editable().cloned(), &self.view) else { return };
        let mut wanted: Vec<RowKey> = self.edits.updated().iter().map(|u| u.key.clone()).collect();
        wanted.extend(self.edits.deleted().iter().cloned());
        for at in 0..view.len {
            if wanted.is_empty() {
                break;
            }
            let Some(key) = row_in(&view.chunks, &view.starts, at).and_then(|r| editable.key_of(r))
            else {
                continue;
            };
            if let Some(i) = wanted.iter().position(|k| *k == key) {
                wanted.swap_remove(i);
                self.edited.insert(at, key);
            }
        }
    }

    /// The grid's columns made for the table's structure: its key, nullable and writable
    /// columns (the others read only).
    pub(super) fn edit_columns(&mut self) {
        let Some(editable) = self.editable().cloned() else { return };
        for (i, column) in self.columns.iter_mut().enumerate() {
            let info = editable.column(i);
            column.key = editable.in_key(i);
            column.nullable = info.is_none_or(|c| c.nullable);
            column.editable = editable.writable(i);
            // An expression (or the row id) is the engine's too: computed.
            column.computed = info.is_none_or(|c| c.generated.is_some());
            column.generated = info.is_some_and(|c| c.auto_increment);
        }
        self.columns_editable = true;
    }
}
