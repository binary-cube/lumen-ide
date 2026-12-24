//! Why a port couldn't do what it was asked: a kind the module tells the user in their own
//! words (its locales), and what the system said, kept for the log and a "details" line —
//! never a sentence written in the code and shown as it is.
//!
//! Built fluently: `Failure::new(FailureKind::Invalid).detail("a name with a /")`, or from
//! the disk's error (`Failure::from(io_error)`).

use std::fmt;

/// What kind of failure it is: what the user is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FailureKind {
    /// What was asked for isn't there (a file, a place).
    Missing,
    /// The system refused (permissions, a lock held elsewhere).
    Denied,
    /// What was given can't be taken (a name, a format, a value out of its range).
    Invalid,
    /// It's bigger than what's read or written at a time.
    TooLarge,
    /// It isn't text.
    NotText,
    /// Something else is using it, or it's busy: later may work.
    Busy,
    /// The work stopped before it ended (its worker fell): nothing was decided.
    Stopped,
    /// Anything else: its detail says what.
    Other,
}

/// A port's failure: its kind and what the system said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    /// What the system or the parser said (for the log and a "details" line; may be empty).
    pub detail: String,
}

impl Failure {
    /// A failure of `kind`, with nothing more said.
    pub fn new(kind: FailureKind) -> Self {
        Self { kind, detail: String::new() }
    }

    /// The same, with what the system said.
    pub fn detail(self, detail: impl fmt::Display) -> Self {
        Self { detail: detail.to_string(), ..self }
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Self {
        use std::io::ErrorKind;
        let kind = match error.kind() {
            ErrorKind::NotFound => FailureKind::Missing,
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => FailureKind::Denied,
            ErrorKind::InvalidInput | ErrorKind::InvalidData | ErrorKind::InvalidFilename => {
                FailureKind::Invalid
            }
            ErrorKind::FileTooLarge | ErrorKind::StorageFull => FailureKind::TooLarge,
            ErrorKind::ResourceBusy | ErrorKind::WouldBlock | ErrorKind::TimedOut => {
                FailureKind::Busy
            }
            _ => FailureKind::Other,
        };
        Self::new(kind).detail(error)
    }
}

impl fmt::Display for Failure {
    /// The detail, else the kind: for the log, never for the user.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.detail.is_empty() {
            write!(f, "{:?}", self.kind)
        } else {
            f.write_str(&self.detail)
        }
    }
}

impl std::error::Error for Failure {}

#[cfg(test)]
#[path = "../tests/unit/failure.rs"]
mod tests;
