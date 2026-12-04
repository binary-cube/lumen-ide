//! The Task Manager's domain: what a look at the app finds and the values over time
//! ([`collector`]: the frame, the history) and how the parts are grouped ([`model`]). Pure:
//! the looks are run by the module's hub, worked out by its sampler from the system's
//! measures.

pub mod collector;
pub mod model;
