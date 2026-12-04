//! The project's documents told to its servers: opened, changed, closed, saved, changed on the disk.

use super::*;

impl ProjectServers {
    pub(super) fn opened(&self, e: &DocumentOpened) {
        self.with(|s| {
            let doc = OpenDoc {
                path: e.path.clone(),
                language: e.language.clone(),
                version: e.version,
                text: e.text.clone(),
                server: None,
            };
            s.docs.insert(e.document, doc);
            self.route(s, e.document);
        });
    }

    pub(super) fn changed(&self, e: &DocumentChanged) {
        self.with(|s| {
            let Some(doc) = s.docs.get_mut(&e.document) else { return };
            doc.version = e.version;
            doc.text = e.text.clone();
            if let Some(server) = doc.server.and_then(|id| s.servers.iter().find(|r| r.id == id)) {
                server.client.change(e.document, e.version, e.text.clone());
            }
        });
    }

    pub(super) fn closed(&self, document: DocumentId) {
        self.with(|s| {
            let Some(doc) = s.docs.remove(&document) else { return };
            if let Some(server) = doc.server.and_then(|id| s.servers.iter().find(|r| r.id == id)) {
                server.client.close(document);
            }
        });
    }

    pub(super) fn saved(&self, path: &Path) {
        self.with(|s| {
            for doc in s.docs.values().filter(|d| d.path == path) {
                if let Some(server) =
                    doc.server.and_then(|id| s.servers.iter().find(|r| r.id == id))
                {
                    server.client.saved(path.to_path_buf());
                }
            }
        });
    }

    /// Files changed on disk: each server hears those its patterns name.
    pub(super) fn disk(&self, changes: Vec<(PathBuf, FileEvent)>) {
        let marks = self.marks.get();
        let excluded = |path: &Path| {
            path.strip_prefix(&self.root)
                .is_ok_and(|r| marks.is_excluded(&r.to_string_lossy().replace('\\', "/")))
        };
        self.with(|s| {
            for server in &s.servers {
                let heard: Vec<(PathBuf, FileEvent)> = changes
                    .iter()
                    .filter(|(path, _)| {
                        path.strip_prefix(&server.root).is_ok_and(|relative| {
                            let relative = relative.to_string_lossy().replace('\\', "/");
                            !kernel::paths::in_dependencies(path)
                                && !excluded(path)
                                && server.spec.watches(&relative)
                        })
                    })
                    .cloned()
                    .collect();
                server.client.watched(heard);
            }
        });
    }
}
