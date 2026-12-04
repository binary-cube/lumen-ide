//! The interface's motion (Settings → Appearance → "Animations"): on, off, or as the system
//! asks (still when it asks for less motion; the default). Applied through
//! `kernel::anim::set_still`: off, every movement is at its end at once (a zero time), nothing
//! else changes; "as the system" follows its setting, asked every few seconds by the window.

use std::sync::atomic::{AtomicU8, Ordering};

use i18n::t;
use settings_model::SettingsService;
use workbench_model::{SettingsBlock, SettingsContribution, SettingsRow, SettingsScope};

use crate::settings::ANIMATIONS;

/// The choices: (saved value, its label's key), in their order.
const CHOICES: [(&str, &str); 3] = [
    ("system", "settings.animations_system"),
    ("on", "settings.animations_on"),
    ("off", "settings.animations_off"),
];

/// The choice saved (its place in [`CHOICES`]).
// process-wide: the user's setting, the same for every window.
static CHOSEN: AtomicU8 = AtomicU8::new(0);

fn place(value: &str) -> u8 {
    CHOICES.iter().position(|(v, _)| *v == value).unwrap_or(0) as u8
}

/// The interface stands still now: off, or as the system and it asks for less motion.
pub fn still(system_asks: bool) -> bool {
    match CHOSEN.load(Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => system_asks,
    }
}

/// The "Animations" block, in Appearance.
#[derive(Debug)]
pub struct MotionSettings;

impl SettingsContribution for MotionSettings {
    fn id(&self) -> &'static str {
        "animations"
    }

    fn page(&self) -> &'static str {
        "appearance"
    }

    fn order(&self) -> u16 {
        140
    }

    fn apply(&self, settings: &SettingsService) {
        CHOSEN.store(place(&settings.get(&ANIMATIONS)), Ordering::Relaxed);
        // On or off take at once; "as the system" at the window's next look at it.
        match CHOSEN.load(Ordering::Relaxed) {
            1 => kernel::anim::set_still(false),
            2 => kernel::anim::set_still(true),
            _ => {}
        }
    }

    fn block(&self, scope: SettingsScope<'_>) -> SettingsBlock {
        let settings = scope.settings;
        SettingsBlock {
            title: t("settings.animations"),
            detail: t("settings.animations_detail"),
            rows: vec![SettingsRow::Choices {
                key: "animations",
                detail: t("settings.animations_choice_detail"),
                default: Some(i64::from(place(&ANIMATIONS.default_value()))),
                label: t("settings.animations_choice"),
                choices: CHOICES.iter().enumerate().map(|(i, (_, k))| (i as i64, t(k))).collect(),
                current: i64::from(place(&settings.get(&ANIMATIONS))),
            }],
        }
    }

    fn choose(&self, scope: SettingsScope<'_>, key: &'static str, value: i64) {
        if key != "animations" {
            return;
        }
        let Some((saved, _)) = CHOICES.get(value as usize) else { return };
        if let Err(e) = scope.settings.set(&ANIMATIONS, (*saved).to_owned()) {
            tracing::warn!(error = %e, "can't save the animations' setting");
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/motion_settings.rs"]
mod tests;
