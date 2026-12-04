//! What Focus mode asks of the window: while it's on, the region being worked in stands out
//! as its settings say (how gray, how dim, what it follows) and the theme's animated
//! effects stand still; off, nothing.

use workbench_model::{EmphasisRequest, RegionEmphasis};

use std::sync::Arc;

use crate::settings::Config;
use crate::state::FocusState;

/// The request for `config`, while `on`.
pub fn request(on: bool, config: &Config) -> Option<EmphasisRequest> {
    on.then_some(EmphasisRequest {
        gray: config.gray,
        dim: config.dim,
        follow: config.follow,
        pause_effects: true,
    })
}

/// Its region emphasis: the module's state and the settings now.
#[derive(Debug)]
pub struct FocusEmphasis(pub Arc<FocusState>);

impl RegionEmphasis for FocusEmphasis {
    fn request(&self) -> Option<EmphasisRequest> {
        request(self.0.is_on(), &crate::settings::config())
    }
}

#[cfg(test)]
#[path = "../tests/unit/policy.rs"]
mod tests;
