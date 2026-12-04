//! The profiler's models (plan 104k, on `reactive`): what its views show, kept in step by
//! messages; the disk read by the work their effects start, never by the views.
//!
//! - [`recordings`]: the recordings kept, listed again when one is written or deleted; a
//!   summary read for the clipboard.
//! - [`reading`]: a recording opened, read and made into its page once.

pub mod flame;
pub mod prepared;
pub mod reading;
pub mod recordings;
pub mod words;
