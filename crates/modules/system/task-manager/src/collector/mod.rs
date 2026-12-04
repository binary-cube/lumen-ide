//! The Task Manager's collector: what it works out at each look ([`sample`], from the
//! system's measures) and the window's hub running the looks for its views ([`hub`]), over the
//! domain's frame and history (re-exported here).

pub mod hub;
mod sample;

pub use hub::{Hub, HubInfo, Subscription, configure};
pub use sample::*;
pub use task_manager_domain::collector::*;
