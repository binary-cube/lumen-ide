//! The request run: sent now, its work taken at the poll, its response followed.

use super::*;

impl RequestEditor {
    /// Send: written first, then run (with what it uses, as its file's requests run).
    pub(super) fn send(&mut self) {
        self.save(true);
    }

    pub(super) fn run_now(&mut self) {
        let place = self.file.model().place.get();
        let (Some(data), Some(index)) = (&self.data, place.index) else { return };
        let parsed = http_requests::parse(&place.text);
        let Some(request) = parsed.requests.get(index) else { return };
        crate::job::run_at(&data.runs, (&data.file, &place.text), request.range.start);
        self.part = Some(Part::Body);
    }

    /// What came back from the file's model: the draft read (the form filled from it), the
    /// text changed (what `{{` offers from it read again), a send written (run now).
    pub(super) fn take_work(&mut self) -> bool {
        let mut changed = self.file.drain().changed;
        let m = self.file.model();
        let (loaded, placed, sent) = (m.loaded.stamp(), m.place.stamp(), m.sent.stamp());
        if self.seen.1.changed(placed) {
            self.file_names = None;
        }
        if self.seen.0.changed(loaded)
            && let Some(draft) = self.file.model().loaded.get().clone()
        {
            self.form = Some(Form::of(&draft));
            // Each table with its empty row to type a new entry in.
            for table in [Table::Params, Table::Headers, Table::Form, Table::Multipart] {
                self.ensure_new_row(table);
            }
            if std::mem::take(&mut self.choose_url)
                && self.focus == Some(Focus::Url)
                && let Some(input) = self.input(Focus::Url)
            {
                input.select_all();
            }
            changed = true;
        }
        if self.seen.2.changed(sent) && *self.file.model().sent.get() > 0 {
            self.run_now();
        }
        changed
    }

    /// Its latest run's response shown (made again when another run came, or another part
    /// was chosen).
    pub(super) fn follow_response(&mut self) {
        let Some(data) = &self.data else { return };
        let Some(label) = self.place().label.clone() else { return };
        let file = &data.file;
        let latest = data.runs.with_shown(|s| {
            s.runs.get().iter().rev().find(|r| r.file == *file && r.label == label).cloned()
        });
        let Some(run) = latest else {
            self.response = None;
            return;
        };
        let part = self.part();
        if self.response.as_ref().is_some_and(|(id, p, _)| *id == run.id && *p == part) {
            return;
        }
        self.response =
            Some((run.id, part, ResponseView::new(Arc::clone(&data.runs), run.id, part)));
    }
}
