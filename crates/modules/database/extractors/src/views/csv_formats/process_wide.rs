//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

/// The formats given, waiting for [`GIVEN`].
// process-wide: the formats the app gave, waiting to be taken.
pub(super) static GIVEN_FORMATS: Mutex<Option<Vec<CsvFormat>>> = Mutex::new(None);
