//! What a panel or a view is given of the modules' load ([`Loaded`], plan 102f), through
//! `set_data`.

use std::sync::Arc;

pub use extensions::Loaded;

/// What a panel or a view is given of the load (`set_data`).
#[derive(Debug, Clone)]
pub struct LoadedData(pub Arc<Loaded>);
