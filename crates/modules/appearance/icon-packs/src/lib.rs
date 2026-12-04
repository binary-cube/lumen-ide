//! Icon packs with other drawings for the interface, each a module (on / off in the
//! settings like any other): Lucide, Tabler, Phosphor, Material Symbols, Remix Icon,
//! Heroicons, Fluent, Iconoir, Bootstrap Icons, Octicons, Ionicons. Their data
//! (`data/<pack>.svgs`, made by `cargo xtask icon-packs`) holds only the drawings of our icon
//! names; it sits in the binary untouched until the pack is chosen — then its index is read
//! on the first icon drawn, and dropped when another pack is chosen. What a pack lacks is
//! drawn from our own set.
//!
//! The file icon sets (Material Icon Theme, Catppuccin, Symbols, vscode-icons) are modules
//! the same way: their rules and drawings (`data/<set>-files.map`, `.svgs`), read once
//! chosen.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use icons::IconPack;

/// A file icon set's module: it contributes its set.
#[derive(Debug)]
pub struct FileSetModule {
    manifest: &'static ModuleManifest,
    set: fn() -> DataFileSet,
}

impl Module for FileSetModule {
    fn manifest(&self) -> &ModuleManifest {
        self.manifest
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute::<Arc<dyn icons::FileIconSet>>(Arc::new((self.set)()));
        Ok(())
    }
}

/// Declares a file icon set: its module's manifest (`icons.files-<id>`) and how it's made
/// from its data (`data/<id>-files.map`, `.svgs`).
macro_rules! file_set {
    ($manifest:ident, $make:ident, $id:literal, $name:literal, $credit:literal, $what:literal) => {
        static $manifest: ModuleManifest = ModuleManifest {
            id: ModuleId::new_static(concat!("icons.files-", $id)),
            name: concat!($name, " file icons"),
            description: $what,
            depends_on: &[],
            info: extensions::ModuleInfo {
                icon: "file",
                author: Some($credit),
                ..extensions::ModuleInfo::BUILT_IN
            },
        };

        pub fn $make() -> DataFileSet {
            DataFileSet::new(
                ($id, $name, $credit),
                (
                    include_str!(concat!("../data/", $id, "-files.map")),
                    include_str!(concat!("../data/", $id, "-files.svgs")),
                ),
            )
        }
    };
}

file_set!(
    MATERIAL_FILES,
    material_files,
    "material",
    "Material Icon Theme",
    "Material Extensions · MIT",
    "Material Icon Theme's colored icons for files and folders (MIT)"
);
file_set!(
    CATPPUCCIN_FILES,
    catppuccin_files,
    "catppuccin",
    "Catppuccin",
    "Catppuccin · MIT",
    "Catppuccin's pastel icons for files and folders, its Mocha flavor (MIT)"
);
file_set!(
    SYMBOLS_FILES,
    symbols_files,
    "symbols",
    "Symbols",
    "Miguel Solorio · MIT",
    "Symbols' minimal icons for files and folders (MIT)"
);
file_set!(
    VSCODE_FILES,
    vscode_files,
    "vscode",
    "vscode-icons",
    "Roberto Huertas · MIT",
    "vscode-icons' colored icons for files and folders (MIT)"
);

/// Every file icon set's module, in their order in the settings.
pub fn file_set_modules() -> Vec<FileSetModule> {
    [
        (&MATERIAL_FILES, material_files as fn() -> DataFileSet),
        (&CATPPUCCIN_FILES, catppuccin_files),
        (&SYMBOLS_FILES, symbols_files),
        (&VSCODE_FILES, vscode_files),
    ]
    .into_iter()
    .map(|(manifest, set)| FileSetModule { manifest, set })
    .collect()
}

/// A pack's module: it contributes its pack.
#[derive(Debug)]
pub struct PackModule {
    manifest: &'static ModuleManifest,
    pack: fn() -> DataPack,
}

impl Module for PackModule {
    fn manifest(&self) -> &ModuleManifest {
        self.manifest
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute::<Arc<dyn IconPack>>(Arc::new((self.pack)()));
        Ok(())
    }
}

/// Declares a pack: its module's manifest and how it's made from its data.
macro_rules! pack {
    ($manifest:ident, $make:ident, $id:literal, $name:literal, $credit:literal, $what:literal) => {
        static $manifest: ModuleManifest = ModuleManifest {
            id: ModuleId::new_static(concat!("icons.", $id)),
            name: concat!($name, " icons"),
            description: $what,
            depends_on: &[],
            info: extensions::ModuleInfo {
                icon: "image",
                author: Some($credit),
                ..extensions::ModuleInfo::BUILT_IN
            },
        };

        fn $make() -> DataPack {
            DataPack::new(($id, $name), ($credit, include_str!(concat!("../data/", $id, ".svgs"))))
        }
    };
}

pack!(
    LUCIDE,
    lucide,
    "lucide",
    "Lucide",
    "Lucide Contributors · ISC",
    "Lucide's drawings for the interface's icons (ISC)"
);
pack!(
    TABLER,
    tabler,
    "tabler",
    "Tabler",
    "Paweł Kuna · MIT",
    "Tabler's drawings for the interface's icons (MIT)"
);
pack!(
    PHOSPHOR,
    phosphor,
    "phosphor",
    "Phosphor",
    "Phosphor Icons · MIT",
    "Phosphor's drawings for the interface's icons (MIT)"
);
pack!(
    MATERIAL,
    material,
    "material",
    "Material Symbols",
    "Google · Apache-2.0",
    "Material Symbols' drawings for the interface's icons (Apache-2.0)"
);
pack!(
    REMIX,
    remix,
    "remix",
    "Remix Icon",
    "Remix Design · Apache-2.0",
    "Remix Icon's drawings for the interface's icons (Apache-2.0)"
);
pack!(
    HEROICONS,
    heroicons,
    "heroicons",
    "Heroicons",
    "Tailwind Labs · MIT",
    "Heroicons' drawings for the interface's icons (MIT)"
);
pack!(
    FLUENT,
    fluent,
    "fluent",
    "Fluent",
    "Microsoft · MIT",
    "Fluent UI System Icons' drawings for the interface's icons (MIT)"
);

pack!(
    ICONOIR,
    iconoir,
    "iconoir",
    "Iconoir",
    "Luca Burgio · MIT",
    "Iconoir's drawings for the interface's icons (MIT)"
);
pack!(
    BOOTSTRAP,
    bootstrap,
    "bootstrap",
    "Bootstrap",
    "The Bootstrap Authors · MIT",
    "Bootstrap Icons' drawings for the interface's icons (MIT)"
);
pack!(
    OCTICONS,
    octicons,
    "octicons",
    "Octicons",
    "GitHub · MIT",
    "GitHub's Octicons for the interface's icons (MIT)"
);
pack!(
    IONICONS,
    ionicons,
    "ionicons",
    "Ionicons",
    "Ionic · MIT",
    "Ionicons' drawings for the interface's icons (MIT)"
);

/// Every pack's module, in their order in the settings.
pub fn modules() -> Vec<PackModule> {
    [
        (&LUCIDE, lucide as fn() -> DataPack),
        (&TABLER, tabler),
        (&PHOSPHOR, phosphor),
        (&MATERIAL, material),
        (&REMIX, remix),
        (&HEROICONS, heroicons),
        (&FLUENT, fluent),
        (&ICONOIR, iconoir),
        (&BOOTSTRAP, bootstrap),
        (&OCTICONS, octicons),
        (&IONICONS, ionicons),
    ]
    .into_iter()
    .map(|(manifest, pack)| PackModule { manifest, pack })
    .collect()
}

mod data;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub use data::*;
