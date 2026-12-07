//! Module with the bundled themes (dark, light, Midnight, Arctic, Ember, Paper, Fjord,
//! True Black, Monochrome, Christmas…) and the theme file reader, contributed as a [`ThemeProvider`] (the app discovers it like any
//! module's contribution).
//!
//! The TOML format is described in docs/plan/07-teme.md. The same function [`parse`] also
//! reads user themes (the config folder's `themes/*.toml`), so a new theme means just a
//! new file, no code.

use std::collections::HashMap;

use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use kernel::Rgba;
use serde::Deserialize;
use theming::backdrop::{BackdropKind, BackdropSpec, MAX_BLUR, MAX_OPACITY};
use theming::caret::{Blink, CaretShape, CaretSpec, Motion};
use theming::catalog::ThemeProvider;
use theming::decorations::{
    BindTo, Binding, Condition, DecorationLayer, DecorationsSpec, FieldError, FieldKind,
    FieldValue, LayerKind, LayerSpec, MAX_LAYERS, Merge, valid_name,
};
use theming::options::{Label, MAX_OPTIONS, OptionChoice, OptionKind, OptionValue, ThemeOption};
use theming::{Appearance, TextStyle, Theme, ThemeId};

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("themes"),
    name: "Themes",
    description: "The bundled themes and the theme files' format (the user's themes too)",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "palette", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct ThemesModule;

impl Module for ThemesModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute::<std::sync::Arc<dyn ThemeProvider>>(std::sync::Arc::new(Bundled));
        Ok(())
    }
}

/// The bundled themes and the TOML format.
#[derive(Debug)]
pub struct Bundled;

impl ThemeProvider for Bundled {
    fn bundled(&self) -> Vec<&'static str> {
        builtin_sources().collect()
    }

    fn parse(&self, source: &str) -> Result<Theme, String> {
        parse(source).map_err(|e| e.to_string())
    }
}

/// Themes bundled with the app, in the order they appear when cycling.
const BUILTIN: &[(&str, &str)] = &[
    ("default-dark.toml", include_str!("../../../../../themes/default-dark.toml")),
    ("default-light.toml", include_str!("../../../../../themes/default-light.toml")),
    ("midnight.toml", include_str!("../../../../../themes/midnight.toml")),
    ("arctic.toml", include_str!("../../../../../themes/arctic.toml")),
    ("ember.toml", include_str!("../../../../../themes/ember.toml")),
    ("paper.toml", include_str!("../../../../../themes/paper.toml")),
    ("dracula.toml", include_str!("../../../../../themes/dracula.toml")),
    ("grove.toml", include_str!("../../../../../themes/grove.toml")),
    ("neon.toml", include_str!("../../../../../themes/neon.toml")),
    ("mocha.toml", include_str!("../../../../../themes/mocha.toml")),
    ("retro.toml", include_str!("../../../../../themes/retro.toml")),
    ("onyx.toml", include_str!("../../../../../themes/onyx.toml")),
    ("true-black.toml", include_str!("../../../../../themes/true-black.toml")),
    ("monochrome.toml", include_str!("../../../../../themes/monochrome.toml")),
    ("ocean.toml", include_str!("../../../../../themes/ocean.toml")),
    ("ink.toml", include_str!("../../../../../themes/ink.toml")),
    ("rose.toml", include_str!("../../../../../themes/rose.toml")),
    ("solar-dark.toml", include_str!("../../../../../themes/solar-dark.toml")),
    ("matrix.toml", include_str!("../../../../../themes/matrix.toml")),
    ("cyberpunk.toml", include_str!("../../../../../themes/cyberpunk.toml")),
    ("latte.toml", include_str!("../../../../../themes/latte.toml")),
    ("solar-light.toml", include_str!("../../../../../themes/solar-light.toml")),
    ("sakura.toml", include_str!("../../../../../themes/sakura.toml")),
    ("mint.toml", include_str!("../../../../../themes/mint.toml")),
    ("daylight.toml", include_str!("../../../../../themes/daylight.toml")),
    ("fjord.toml", include_str!("../../../../../themes/fjord.toml")),
    ("dusk.toml", include_str!("../../../../../themes/dusk.toml")),
    ("slate.toml", include_str!("../../../../../themes/slate.toml")),
    ("linen.toml", include_str!("../../../../../themes/linen.toml")),
    ("lavender.toml", include_str!("../../../../../themes/lavender.toml")),
    ("christmas-dark.toml", include_str!("../../../../../themes/christmas-dark.toml")),
    ("christmas-light.toml", include_str!("../../../../../themes/christmas-light.toml")),
];

/// Text of the bundled themes (templates for the theme configurator).
pub fn builtin_sources() -> impl Iterator<Item = &'static str> {
    BUILTIN.iter().map(|(_, src)| *src)
}

pub fn builtin_themes() -> Vec<Theme> {
    BUILTIN
        .iter()
        .filter_map(|(name, src)| {
            parse(src)
                .inspect_err(|e| tracing::error!(%name, error = %e, "a bundled theme is invalid"))
                .ok()
        })
        .collect()
}

mod file;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub use file::*;
