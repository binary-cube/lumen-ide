//! What a look finds ([`frame`]) and the values over time ([`history`]).

pub mod frame;
pub mod history;

pub use frame::{Frame, Line, Part, ProcessRow, Tick, key};
pub use history::{History, Metric, Ring, Trace};
