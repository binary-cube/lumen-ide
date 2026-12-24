//! The `lang-php` module's infrastructure: the PHP installed on this computer found
//! ([`interpreter`]: its program and its version, looked for once).

pub mod interpreter;

use std::path::PathBuf;

/// The local system, as the module's domain asks it ([`lang_php_domain::Outside`]).
#[derive(Debug, Default, Clone, Copy)]
pub struct Local;

impl lang_php_domain::Outside for Local {
    fn installed(&self) -> Option<&'static (String, PathBuf)> {
        interpreter::installed()
    }

    fn known(&self) -> Option<&'static (String, PathBuf)> {
        interpreter::known()
    }
}
