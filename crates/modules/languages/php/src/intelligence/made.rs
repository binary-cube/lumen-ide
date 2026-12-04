//! How PHP's intelligence is made, and how it's shown in a log.

use super::*;

impl PhpIntelligence {
    pub fn new(joined: std::sync::Arc<crate::Joined>) -> Self {
        Self { psr4: Mutex::default(), joined }
    }
}

impl std::fmt::Debug for PhpIntelligence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PhpIntelligence")
    }
}
