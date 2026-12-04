//! What the views read, kept apart from how they draw it (plan 104): a view's list
//! ([`listing`]), on the state's framework.

pub mod listing;

pub use listing::{Listing, ListingMessage, Look};
