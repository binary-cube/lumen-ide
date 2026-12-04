//! A module's state kept in step with its views (plan 104), without a graph of subscribers:
//! a write notes a number (its batch's [`Generation`]); whoever reads compares the number it
//! saw with the one now, at its poll or its paint. Nobody is called at a write, nothing is
//! allocated on the short path.
//!
//! - [`Tracked`]: a value with the generation it was last written at.
//! - [`Derived`]: a value made from others, kept until one of their stamps moves (lazy: made
//!   at the first read after a change, never at the write).
//! - [`Model`]: a module's state and what it does with what arrives ([`Model::Message`]:
//!   a view's action, a worker's result, an event heard), applied in batches by a [`Store`]
//!   at the poll; what follows from a change ([`Model::effects`]) runs after the batch,
//!   never during a write.
//! - [`Inbox`]: how workers and listeners reach a store from any thread; the window is woken
//!   once per batch, however many messages come.
//! - [`Shared`]: a store a project's service and its views share, owned by the UI thread
//!   (checked in tests and debug builds).
//!
//! A store is a module's own: never shared with another module, never in a contract.

mod derived;
mod generation;
mod handoff;
mod model;
mod shared;
mod store;
mod tracked;

pub use derived::Derived;
pub use generation::{Generation, Seen, Write};
pub use handoff::Handoff;
pub use model::{EFFECT_PASSES, Effects, Later, Model};
pub use shared::Shared;
pub use store::{Drained, Inbox, Store};
pub use tracked::Tracked;
