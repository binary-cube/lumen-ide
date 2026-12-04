//! The documents the server is told of: opened, changed (the edits flushed), closed, their diagnostics cleared.

use super::*;

impl Driver {
    pub(super) fn open(&mut self, opened: Opened) {
        let Opened { doc, path, language_id, version, text } = opened;
        let uri = uri::from_path(&path);
        self.docs.insert(
            doc,
            Doc {
                path,
                uri,
                language_id,
                mirror: Mirror::new(text_of(&text), version),
                pending: None,
            },
        );
        if self.ready() {
            self.did_open(doc);
        }
        self.set_ready_state();
    }

    pub(super) fn did_open(&mut self, doc: DocumentId) {
        let Some(d) = self.docs.get_mut(&doc) else { return };
        // What wasn't sent yet is in what's opened.
        if let Some((version, text)) = d.pending.take() {
            d.mirror = Mirror::new(text_of(&text), version);
        }
        let params = json!({"textDocument": {
            "uri": d.uri,
            "languageId": d.language_id,
            "version": lsp_version(d.mirror.version),
            "text": d.mirror.text(),
        }});
        self.notify("textDocument/didOpen", params);
        self.pull_diagnostics(doc);
    }

    pub(super) fn close(&mut self, doc: DocumentId) {
        let Some(d) = self.docs.remove(&doc) else { return };
        self.pulls.remove(&doc);
        if self.ready() {
            self.notify("textDocument/didClose", json!({"textDocument": {"uri": d.uri}}));
        }
        self.set_ready_state();
    }

    /// Sends the changes gathered.
    pub(super) fn flush(&mut self) {
        self.flush_at = None;
        if !self.ready() {
            return;
        }
        let mut messages = Vec::new();
        let mut changed = Vec::new();
        for (doc, d) in &mut self.docs {
            let Some((version, text)) = d.pending.take() else { continue };
            let new = text_of(&text);
            let changes = match self.sync {
                SyncKind::None => {
                    d.mirror = Mirror::new(new, version);
                    continue;
                }
                SyncKind::Full => {
                    let changes = vec![json!({"text": new})];
                    d.mirror = Mirror::new(new, version);
                    changes
                }
                SyncKind::Incremental => match d.mirror.update(&new, version, self.encoding) {
                    Some(change) => vec![change.to_value()],
                    None => continue,
                },
            };
            changed.push(*doc);
            messages.push(json!({
                "textDocument": {"uri": d.uri, "version": lsp_version(version)},
                "contentChanges": changes,
            }));
        }
        for params in messages {
            self.notify("textDocument/didChange", params);
        }
        for doc in changed {
            self.pull_diagnostics(doc);
        }
    }

    pub(super) fn clear_diagnostics(&mut self) {
        if !self.published.is_empty() {
            self.published.clear();
            self.event(Event::DiagnosticsCleared);
        }
    }
}
