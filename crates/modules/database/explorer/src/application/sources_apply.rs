//! What the sources' window waits on after Apply (the component rule): the passwords kept in
//! the background once the catalog took the changes, how that went (told once if it failed),
//! and the window closed once they're kept when OK asked for it.
//!
//! The keeping itself is the catalog's (the explorer's `apply`, its outcome told through this
//! model's inbox from whichever thread kept them): the model has no work of its own and
//! nothing to wait for without an end — an apply with no passwords is kept at once.

use reactive::{Effects, Model, Tracked, Write};

/// Where the passwords of the last Apply are.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Keeping {
    /// Nothing applied, or applied with no passwords: nothing to wait for.
    #[default]
    Idle,
    /// Being kept; `close`: the window closes once they are (OK).
    Pending {
        close: bool,
    },
    Kept,
    /// Not kept: why, and whether it was told (once, as a notification).
    Failed {
        why: String,
        told: bool,
    },
}

/// The model's state.
#[derive(Debug, Default)]
pub struct SourcesApply {
    pub keeping: Tracked<Keeping>,
    /// Applies counted: a late outcome of one before is let go.
    applies: u64,
    /// Closing asked once kept (OK), and the passwords were kept: the window closes.
    pub close_now: Tracked<bool>,
}

/// What changes it.
#[derive(Debug)]
pub enum ApplyMessage {
    /// The catalog took Apply `n`'s changes; `secrets`: it has passwords to keep.
    Applied { n: u64, secrets: bool },
    /// OK: close once the passwords are kept (at once if there are none).
    CloseWhenKept,
    /// Apply `n`'s passwords kept, or why not.
    Kept(u64, Result<(), String>),
    /// The failure was told.
    Told,
}

impl SourcesApply {
    /// The number the next Apply goes by (its outcome is told with it).
    pub fn next(&self) -> u64 {
        self.applies + 1
    }

    /// The failure to tell (once), if there's one not told yet.
    pub fn untold(&self) -> Option<&str> {
        match self.keeping.get() {
            Keeping::Failed { why, told: false } => Some(why),
            _ => None,
        }
    }

    /// Why the passwords weren't kept, while that stands.
    pub fn failure(&self) -> Option<&str> {
        match self.keeping.get() {
            Keeping::Failed { why, .. } => Some(why),
            _ => None,
        }
    }
}

impl Model for SourcesApply {
    type Message = ApplyMessage;
    const NAME: &'static str = "database-sources-apply";

    fn apply(&mut self, message: ApplyMessage, write: &mut Write) {
        match message {
            ApplyMessage::Applied { n, secrets } => {
                self.applies = n;
                let keeping =
                    if secrets { Keeping::Pending { close: false } } else { Keeping::Idle };
                self.keeping.set(write, keeping);
            }
            ApplyMessage::CloseWhenKept => match self.keeping.get().clone() {
                Keeping::Pending { .. } => {
                    self.keeping.set(write, Keeping::Pending { close: true })
                }
                Keeping::Failed { .. } => {}
                Keeping::Idle | Keeping::Kept => self.close_now.set(write, true),
            },
            ApplyMessage::Kept(n, outcome) => {
                if n != self.applies {
                    return;
                }
                let close = matches!(self.keeping.get(), Keeping::Pending { close: true });
                match outcome {
                    Ok(()) => {
                        self.keeping.set(write, Keeping::Kept);
                        if close {
                            self.close_now.set(write, true);
                        }
                    }
                    Err(why) => self.keeping.set(write, Keeping::Failed { why, told: false }),
                }
            }
            ApplyMessage::Told => self.keeping.update(write, |k| {
                if let Keeping::Failed { told, .. } = k {
                    *told = true;
                }
            }),
        }
    }

    fn effects(&mut self, _run: &mut Effects<'_, ApplyMessage>) {}
}

#[cfg(test)]
#[path = "../../tests/unit/application/sources_apply.rs"]
mod tests;
