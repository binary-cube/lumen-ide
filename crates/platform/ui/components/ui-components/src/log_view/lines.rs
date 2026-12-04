//! The log's lines kept: added, cut to the limit, read back.

use super::*;

impl Log {
    /// A log keeping `limit` lines at most (at least one).
    pub fn with_limit(limit: usize) -> Self {
        Self(Arc::new(Mutex::new(Lines {
            entries: VecDeque::new(),
            dropped: 0,
            generation: 0,
            epoch: 0,
            limit: limit.max(1),
            bytes: 0,
        })))
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, Lines> {
        self.0.locked()
    }

    /// Adds a line at the end (the oldest leaves past the limit).
    pub fn push(&self, line: LogLine) {
        let mut lines = self.lock();
        let entry = Entry::of(line);
        lines.bytes += entry.bytes();
        lines.entries.push_back(entry);
        while lines.entries.len() > lines.limit
            || (lines.bytes > BYTE_LIMIT && lines.entries.len() > 1)
        {
            if let Some(gone) = lines.entries.pop_front() {
                lines.bytes = lines.bytes.saturating_sub(gone.bytes());
            }
            lines.dropped += 1;
        }
        lines.generation += 1;
    }

    /// Forgets every line.
    pub fn clear(&self) {
        let mut lines = self.lock();
        lines.dropped += lines.entries.len() as u64;
        lines.entries.clear();
        lines.bytes = 0;
        lines.generation += 1;
        lines.epoch += 1;
    }

    pub fn generation(&self) -> u64 {
        self.lock().generation
    }

    pub fn len(&self) -> usize {
        self.lock().entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn limit(&self) -> usize {
        self.lock().limit
    }

    /// What its lines hold (bytes, an estimate).
    pub fn memory(&self) -> usize {
        self.lock().bytes
    }

    /// Its lines, oldest first.
    pub fn lines(&self) -> Vec<LogLine> {
        self.lock().entries.iter().map(Entry::line).collect()
    }

    /// Every line as copied, one per row.
    pub fn text(&self) -> String {
        let lines = self.lock();
        let mut out = String::new();
        for entry in &lines.entries {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&entry.line().plain());
        }
        out
    }
}
