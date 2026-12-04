//! What the driver does with each message from its server.

use super::*;

impl Driver {
    pub(super) fn handle(&mut self, input: Input) {
        match input {
            Input::Open(opened) => self.open(*opened),
            Input::Change { doc, version, text } => {
                if let Some(d) = self.docs.get_mut(&doc) {
                    d.pending = Some((version, text));
                    self.flush_at.get_or_insert(Instant::now() + self.config.debounce);
                }
            }
            Input::Close(doc) => self.close(doc),
            Input::Saved(path) => {
                if self.ready()
                    && self.save
                    && let Some(d) = self.docs.values().find(|d| d.path == path)
                {
                    let uri = d.uri.clone();
                    self.flush();
                    self.notify("textDocument/didSave", json!({"textDocument": {"uri": uri}}));
                }
            }
            Input::Watched(changes) => {
                if self.ready() {
                    let changes: Vec<Value> = changes
                        .iter()
                        .map(|(path, kind)| json!({"uri": uri::from_path(path), "type": kind.code()}))
                        .collect();
                    self.notify("workspace/didChangeWatchedFiles", json!({"changes": changes}));
                }
            }
            Input::Configure(settings) => {
                self.config.settings = settings;
                if self.ready() {
                    let settings = self.config.settings.clone();
                    self.notify("workspace/didChangeConfiguration", json!({"settings": settings}));
                }
            }
            Input::Ask(ask) => self.ask(*ask),
            Input::Cancel(token) => {
                if let Some(id) =
                    self.pending.iter().find(|(_, p)| p.token == Some(token)).map(|(id, _)| *id)
                {
                    self.cancel(id);
                }
            }
            Input::Restart => {
                self.crashes.clear();
                self.rests = 0;
                self.restart_at = None;
                self.stop_instance();
                self.start_instance();
            }
            Input::Stop => {
                self.finished = true;
            }
            Input::Incoming(generation, message) if generation == self.generation => {
                self.incoming(message)
            }
            Input::Exited(generation) if generation == self.generation => self.exited(),
            Input::Log(generation, line) if generation == self.generation => {
                self.status.log(line);
            }
            Input::Incoming(..) | Input::Exited(_) | Input::Log(..) => {}
        }
    }
}
