//! "Theme configurator" module: a tab where you build your theme starting from an existing one.
//!
//! Three areas: the categories down the left (General, Interface, Syntax, Caret, Effects and
//! the theme's own settings, each with a dot while it has unsaved changes), the chosen
//! category in the middle (its settings in groups, a row each: its label, a line saying what
//! it does, its control, "↺" while it differs from the theme it started from), and a live
//! preview on the right. A search above finds any setting across the categories and jumps to
//! it; the number of unsaved changes is shown beside it, and "Discard" undoes them all.
//! Narrow, the categories become tabs and the preview hides behind a button. Every change is
//! also visible in the editor right away (a temporary theme, `PREVIEW_ID`). The saved theme
//! goes into the global themes folder and is used only in the current project or
//! everywhere; its decorations may also be used with every theme.
//!
//! The module does not touch themes directly: it sends the app requests (`theme.preview`,
//! `theme.save.project`, `theme.save.global`, `theme.cancel`) with the theme text.

use std::path::Path;
use std::sync::Arc;

use application::theme_edit::{EditMessage, ThemeEdit};
use code_intelligence::{ColorFormat, ColorLiteral, ColorProvider};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use i18n::t;
use kernel::{Point, Rect, Rgba};
use reactive::Store;
use render_api::{Layer, Quad, Scene};
use text_layout::{Font, TextSystem};
use theming::caret::{Blink, CaretLook, CaretShape, CaretSpec, Motion};
use theming::decorations::{DecorationLayer, LayerSpec};
use theming::studio::{PREVIEW_ID, StudioInput, ThemeDraft, compose};
use ui_components::color_picker::ColorPart;
use ui_components::control::{Control, Controls, Shown, Thumb};
use ui_components::ds::{self, Ctx, radius};
use ui_components::search_field::SearchField;
use ui_components::{
    AppRequest, ColorPicker, PickerAction, ViewMenuEntry, Viewer, ViewerAction, ViewerKey,
    ViewerKind, ViewerPaint, ViewerProvider,
};
use ui_kit::{TextInput, TextInputStyle, draw_text};

mod application;
mod views;
// The views and their parts, named as the crate's own (its files see them so).
use views::{effects, layout, parts, rows};
mod model;
use model::{Category, SettingId};
use views::preview::*;
use views::rows::Row;

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("view.theme-studio"),
    name: "Theme studio",
    description: "Your own themes: interface and syntax colors, the caret, effects, seen live",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "palette", ..extensions::ModuleInfo::BUILT_IN },
};

/// An effect of the theme edited, as the studio gives it to the others' menus (plan 108): by
/// its place among the theme's effects.
pub const EFFECT: workbench_model::TargetKind = workbench_model::TargetKind("theme.effect");

/// The theme's effect `i`, as a target of its kind.
pub(crate) fn effect_target(i: usize) -> workbench_model::Target {
    workbench_model::Target::thing(EFFECT, std::path::PathBuf::new(), i.to_string())
}

#[derive(Debug, Default)]
pub struct ThemeStudioModule;

impl Module for ThemeStudioModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(Provider));
        // Its own things the others' menus may be asked about (plan 108).
        ctx.contribute(workbench_model::TargetKindSpec {
            kind: EFFECT,
            sample: || effect_target(0),
        });
        ctx.contribute(workbench_model::CommandContribution {
            spec: command_model::CommandSpec {
                id: THEME_STUDIO,
                label: "Theme Studio…",
                menu: Some(command_model::MenuAt::new(
                    workbench_model::menus::sections::APPEARANCE_THEME,
                    20,
                )),
                shortcuts: &[],
            },
            icon: Some("droplet"),
            handler: Arc::new(OpenStudio),
        });
        Ok(())
    }
}

/// Opens the configurator (the workbench's command, implemented here).
pub const THEME_STUDIO: command_model::CommandId = workbench_model::THEME_STUDIO;

/// The configurator in a tab, with the host's themes (one open keeps the user's draft).
struct OpenStudio;

impl workbench_model::CommandHandler for OpenStudio {
    fn run(&self, host: &mut dyn workbench_model::WorkbenchHost) -> bool {
        let Some(input) = host.themes() else { return false };
        host.open_view(&t("studio.title"), EXTENSION, &input)
    }
}

/// Extension of the configurator's virtual path (the app closes it once a theme is saved).
const EXTENSION: &str = theming::studio::STUDIO_VIEW;

#[derive(Debug)]
struct Provider;

impl ViewerProvider for Provider {
    fn id(&self) -> &'static str {
        "theme-studio"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(Studio::default()))
    }
}

/// The color picker works with hex (themes are written in hex).
#[derive(Debug)]
struct Hex;

impl ColorProvider for Hex {
    fn find(&self, _language: &str, _line: &str) -> Vec<ColorLiteral> {
        Vec::new()
    }

    fn parse(&self, text: &str) -> Option<ColorLiteral> {
        let text = text.trim();
        let color = Rgba::from_hex(text)?;
        Some(ColorLiteral { range: 0..text.len(), color, format: ColorFormat::Hex })
    }

    fn format(&self, color: Rgba, _format: ColorFormat) -> String {
        let [r, g, b, a] = color.to_rgba8();
        if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        }
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub(crate) use views::studio::*;
