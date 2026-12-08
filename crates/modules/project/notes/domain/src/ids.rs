//! The identities of a notebook's things: a note, a folder, a label. Each is a UUID v4
//! (never repeated, never a name or a place), written as the usual 36 characters — a
//! note's is also its folder's name on disk.

use std::fmt;

/// An identity's 128 bits as the usual text (`8-4-4-4-12` hexadecimal, lowercase).
fn write_uuid(f: &mut fmt::Formatter<'_>, value: u128) -> fmt::Result {
    let hex = format!("{value:032x}");
    let part = |range: std::ops::Range<usize>| hex.get(range).unwrap_or_default();
    write!(f, "{}-{}-{}-{}-{}", part(0..8), part(8..12), part(12..16), part(16..20), part(20..32))
}

/// An identity read from its text (dashes where the usual text has them, or none; any
/// case); `None`: not one.
fn read_uuid(text: &str) -> Option<u128> {
    let text = text.trim();
    let dashed = text.len() == 36
        && text.char_indices().all(|(i, c)| matches!(i, 8 | 13 | 18 | 23) == (c == '-'));
    let hex: String = if dashed { text.replace('-', "") } else { text.to_owned() };
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok()
}

macro_rules! identity {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(u128);

        impl $name {
            /// The identity of these 128 bits (a new one: `kernel::id::new_uuid`).
            pub const fn of(value: u128) -> Self {
                Self(value)
            }

            pub const fn get(self) -> u128 {
                self.0
            }

            /// Read from its text; `None`: not an identity.
            pub fn parse(text: &str) -> Option<Self> {
                read_uuid(text).map(Self)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write_uuid(f, self.0)
            }
        }
    };
}

identity!(
    /// A note's identity: also its folder's name.
    NoteId
);
identity!(
    /// A folder's identity (folders live in the notebook only).
    FolderId
);
identity!(
    /// A label's identity: renamed or recolored, it stays the same label.
    LabelId
);

#[cfg(test)]
#[path = "../tests/unit/ids.rs"]
mod tests;
