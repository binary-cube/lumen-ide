//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use std::sync::{Arc, Mutex};

// process-wide: made once per language (the messages' generation), the same for every view.
pub(super) static KEPT: Mutex<Option<(u64, Arc<[String; 3]>)>> = Mutex::new(None);
