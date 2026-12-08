//! The notes' disk in memory: what's written is kept, what's read comes from it.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;

use notes_domain::{
    Attachment, Loaded, Note, NoteId, NoteMeta, Notebook, NotesStore, TextHit, excerpt,
};

/// A note kept: its metadata and its pages' texts.
#[derive(Debug, Clone, Default)]
pub(crate) struct Kept {
    pub meta: Option<NoteMeta>,
    pub pages: BTreeMap<String, String>,
    pub attachments: Vec<String>,
}

/// The disk (see the module's doc).
#[derive(Debug, Default)]
pub(crate) struct FakeStore {
    pub notebook: Mutex<Notebook>,
    pub notes: Mutex<BTreeMap<NoteId, Kept>>,
    pub trashed: Mutex<Vec<NoteId>>,
}

impl FakeStore {
    fn note(id: NoteId, kept: &Kept) -> Note {
        let meta = kept.meta.clone().unwrap_or_else(|| NoteMeta::new("", 0));
        let mut pages: Vec<String> = kept.pages.keys().cloned().collect();
        pages.sort_by_key(|p| *p != meta.main);
        let text = kept.pages.get(&meta.main).cloned().unwrap_or_default();
        let attachments = kept
            .attachments
            .iter()
            .map(|name| notes_domain::AttachedFile { name: name.clone(), bytes: 1 })
            .collect();
        Note { id, meta, pages, excerpt: excerpt::excerpt(&text, excerpt::EXCERPT), attachments }
    }
}

impl NotesStore for FakeStore {
    fn dir(&self) -> PathBuf {
        PathBuf::from("/project/.data/notes")
    }

    fn load(&self) -> Loaded {
        let notes = self.notes.lock().unwrap();
        let ids: Vec<NoteId> = notes.keys().copied().collect();
        drop(notes);
        Loaded {
            notebook: self.load_notebook(&ids),
            notes: ids.iter().filter_map(|id| self.read_note(*id)).collect(),
        }
    }

    fn load_notebook(&self, ids: &[NoteId]) -> Notebook {
        notes_domain::format::reconciled(self.notebook.lock().unwrap().clone(), ids)
    }

    fn read_note(&self, id: NoteId) -> Option<Note> {
        self.notes.lock().unwrap().get(&id).map(|k| Self::note(id, k))
    }

    fn save_notebook(&self, notebook: &Notebook) -> io::Result<()> {
        *self.notebook.lock().unwrap() = notebook.clone();
        Ok(())
    }

    fn create_note(&self, id: NoteId, meta: &NoteMeta, text: &str) -> io::Result<Note> {
        let mut kept = Kept { meta: Some(meta.clone()), ..Kept::default() };
        kept.pages.insert(meta.main.clone(), text.to_owned());
        let note = Self::note(id, &kept);
        self.notes.lock().unwrap().insert(id, kept);
        Ok(note)
    }

    fn save_meta(&self, id: NoteId, meta: &NoteMeta) -> io::Result<()> {
        let mut notes = self.notes.lock().unwrap();
        let kept = notes.get_mut(&id).ok_or_else(|| io::Error::other("gone"))?;
        kept.meta = Some(meta.clone());
        Ok(())
    }

    fn trash(&self, ids: &[NoteId]) -> io::Result<()> {
        let mut notes = self.notes.lock().unwrap();
        for id in ids {
            notes.remove(id);
        }
        self.trashed.lock().unwrap().extend_from_slice(ids);
        Ok(())
    }

    fn add_page(&self, id: NoteId, name: &str, text: &str) -> io::Result<String> {
        let mut notes = self.notes.lock().unwrap();
        let kept = notes.get_mut(&id).ok_or_else(|| io::Error::other("gone"))?;
        let name =
            notes_domain::names::unique(&notes_domain::names::page_name(name, "page"), |n| {
                kept.pages.contains_key(n)
            });
        kept.pages.insert(name.clone(), text.to_owned());
        Ok(name)
    }

    fn delete_attachment(&self, id: NoteId, name: &str) -> io::Result<()> {
        let mut notes = self.notes.lock().unwrap();
        let kept = notes.get_mut(&id).ok_or_else(|| io::Error::other("gone"))?;
        let before = kept.attachments.len();
        kept.attachments.retain(|a| a != name);
        if kept.attachments.len() == before {
            return Err(io::Error::other("no such attachment"));
        }
        Ok(())
    }

    fn attach(&self, id: NoteId, attachment: &Attachment) -> io::Result<String> {
        let mut notes = self.notes.lock().unwrap();
        let kept = notes.get_mut(&id).ok_or_else(|| io::Error::other("gone"))?;
        let name = match attachment {
            Attachment::File(path) => {
                path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            }
            Attachment::Bytes { name, .. } | Attachment::Pixels { name, .. } => name.clone(),
        };
        kept.attachments.push(name.clone());
        Ok(name)
    }

    fn search(&self, ids: &[NoteId], words: &[String]) -> Vec<TextHit> {
        let notes = self.notes.lock().unwrap();
        ids.iter()
            .filter_map(|id| {
                let all = notes
                    .get(id)?
                    .pages
                    .values()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_lowercase();
                words
                    .iter()
                    .all(|w| all.contains(w.as_str()))
                    .then(|| TextHit { id: *id, line: String::new() })
            })
            .collect()
    }
}
