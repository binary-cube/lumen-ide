//! A document's tables as a model (the component rule): what "Open as Chart" found in the
//! text (on a worker: every table it holds, the text read up to [`MAX_TEXT`]) and which one is
//! drawn. A newer document read replaces an older one's answer; a read that fell leaves no
//! table, never a read for ever.

use std::sync::Arc;

use data_tables::{DataTable, Limits};
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

/// The most bytes of a document read for tables (past it, the rest is left).
pub const MAX_TEXT: usize = 64 << 20;

/// A document to find tables in: its name (its kind is told by it) and its text.
#[derive(Debug, Clone)]
pub struct ChartOf {
    pub name: String,
    pub text: Arc<str>,
}

/// The model's state.
#[derive(Debug, Default)]
pub struct ChartTables {
    /// The tables found (`None`: still reading).
    pub tables: Tracked<Option<Vec<Arc<DataTable>>>>,
    /// The table drawn.
    pub shown: Tracked<usize>,
    asked: Option<ChartOf>,
    reads: u64,
}

/// What changes it.
#[derive(Debug)]
pub enum TablesMessage {
    Read(ChartOf),
    Found(u64, Vec<DataTable>),
    Show(usize),
}

impl ChartTables {
    /// The tables found, none while reading.
    pub fn found(&self) -> &[Arc<DataTable>] {
        self.tables.get().as_deref().unwrap_or_default()
    }

    /// Still reading (asked, nothing found yet).
    pub fn reading(&self) -> bool {
        self.reads > 0 && self.tables.get().is_none()
    }
}

impl Model for ChartTables {
    type Message = TablesMessage;
    const NAME: &'static str = "chart-tables";

    fn apply(&mut self, message: TablesMessage, write: &mut Write) {
        match message {
            TablesMessage::Read(of) => {
                self.asked = Some(of);
                self.reads += 1;
                self.tables.set(write, None);
                self.shown.set_if_changed(write, 0);
            }
            TablesMessage::Found(read, tables) => {
                if read != self.reads {
                    return;
                }
                self.tables.set(write, Some(tables.into_iter().map(Arc::new).collect()));
                self.shown.set_if_changed(write, 0);
            }
            TablesMessage::Show(i) => {
                if i < self.found().len() {
                    self.shown.set_if_changed(write, i);
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, TablesMessage>) {
        let Some(of) = self.asked.take() else { return };
        let read = self.reads;
        let job = move || {
            let end = of.text.floor_char_boundary(MAX_TEXT.min(of.text.len()));
            let tables = data_tables::tables(&of.name, &of.text[..end], Limits::default());
            TablesMessage::Found(read, tables)
        };
        // A read that fell: read, with nothing (never a read for ever).
        let gave = TablesMessage::Found(read, Vec::new());
        run.start_or(Work::on(crate::PREPARE_THREAD), ("read", read), (job, gave));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/tables.rs"]
mod tests;
