//! Document bounded context: text content and editing (buffer, selections, transactions, history).

pub mod application;
pub mod domain;
pub mod events;

pub use application::closing::{CloseDocuments, CloseStep, OpenDocuments};
pub use application::commands;
pub use application::find::{FindState, WholeSearch};
pub use application::storage::{
    Convert, DocumentStorage, Fill, PreparedSave, SaveContents, open_document, prepare_save,
    probe_text, save_document,
};
pub use domain::buffer::{Chunks, TextBuffer, TextSnapshot};
pub use domain::convert::{CONVERT_PIECE, Converter, write_encoded};
pub use domain::document::{Document, Indent, SaveCleanup};
pub use domain::edit::{Assoc, ChangeMap, Edit, OffsetMap, TextChange, Transaction};
pub use domain::encoding::{
    Decoded, Encoding, LineEnding, MAX_LARGE_LEN, MAX_TEXT_LEN, TextCheck, check_text, decode,
    decode_as, large_format, represents_chunks,
};
pub use domain::history::EditKind;
pub use domain::movement::{Motion, visual_column, visual_width};
pub use domain::pieces::{SourceError, TextSource};
pub use domain::search::{LineMatch, Matcher, SearchError, SearchQuery};
pub use domain::selection::{Selection, Selections};
pub use domain::tab_stops::{Place, TabStops};
