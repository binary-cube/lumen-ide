//! `cargo xtask new-module <group> <name>`: a module made in the shape every module has, ready
//! for the gate without a line changed:
//!
//! ```text
//! crates/modules/<group>/<name>/
//!   Cargo.toml            its dependencies: the module contract and the texts
//!   locales/{ro,en}.toml  its texts (`i18n::module_texts!`)
//!   src/lib.rs            its manifest and `activate` (its contributions), nothing else
//!   tests/unit/lib.rs     the mirror of src/lib.rs: it activates
//!   domain/               its family's domain crate (`<name>-domain`): its rules, pure
//!   infra/                its family's infrastructure (`<name>-infra`): its I/O, on the domain
//! ```
//!
//! (plan 104, variant B: every module has all three, its rules and its I/O with their place and
//! their bounds from the start), and their place everywhere else: workspace members and
//! dependencies (root `Cargo.toml`), the
//! end of `modules.toml` (then the app's side written: `modules_list`). Its layer is the
//! modules' (`architecture.toml` covers every folder under `crates/modules`).

use std::path::Path;

/// What the module is called: its group's folder, its folder (also its package), its id
/// (`<group>.<name>`), its type (`<Name>Module`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewModule {
    pub group: String,
    pub name: String,
}

impl NewModule {
    /// A group and a name of lowercase words joined by `-`, else why not.
    pub fn new(group: &str, name: &str) -> Result<Self, String> {
        let valid = |s: &str| {
            !s.is_empty()
                && s.split('-').all(|w| {
                    !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                })
        };
        if !valid(group) || !valid(name) {
            return Err(
                "a group and a name of lowercase words joined by `-` (`tools new-thing`)".into()
            );
        }
        Ok(Self { group: group.into(), name: name.into() })
    }

    /// Its folder, from the workspace's root.
    pub fn dir(&self) -> String {
        format!("crates/modules/{}/{}", self.group, self.name)
    }

    /// Its family's domain and infrastructure crates: (folder from the module's, package).
    pub fn family(&self) -> [(&'static str, String); 2] {
        [("domain", format!("{}-domain", self.name)), ("infra", format!("{}-infra", self.name))]
    }

    fn lib(&self) -> String {
        self.name.replace('-', "_")
    }

    fn type_name(&self) -> String {
        let words: String = self
            .name
            .split('-')
            .map(|w| {
                let mut chars = w.chars();
                chars.next().map_or_else(String::new, |c| {
                    c.to_ascii_uppercase().to_string() + chars.as_str()
                })
            })
            .collect();
        format!("{words}Module")
    }

    /// Its files: (path from its folder, text).
    pub fn files(&self) -> Vec<(&'static str, String)> {
        let (name, lib, ty, id) =
            (&self.name, self.lib(), self.type_name(), format!("{}.{}", self.group, self.name));
        let cargo = format!(
            "[package]\nname = \"{name}\"\ndescription = \"What the module brings, in a sentence.\"\n\
             edition.workspace = true\nrust-version.workspace = true\npublish.workspace = true\n\n\
             [lib]\ndoctest = false\n\n[dependencies]\nextensions.workspace = true\ni18n.workspace = true\n\
             {name}-domain.workspace = true\n{name}-infra.workspace = true\n\n\
             [lints]\nworkspace = true\n"
        );
        let part = |package: &str, what: &str, deps: &str| {
            format!(
                "[package]\nname = \"{package}\"\ndescription = \"{what}\"\n\
                 edition.workspace = true\nrust-version.workspace = true\npublish.workspace = true\n\n\
                 [lib]\ndoctest = false\n\n[dependencies]\n{deps}\n[lints]\nworkspace = true\n"
            )
        };
        let domain_doc = format!(
            "The {name} module's domain: its models and rules, pure (only kernel, reactive and the \
             common domains)."
        );
        let infra_doc = format!(
            "The {name} module's infrastructure: its disk, network and processes, implementing \
             its domain's ports."
        );
        let source = format!(
            "//! What the module brings and how it behaves: what it contributes, what runs where, what it\n\
             //! keeps and when it lets it go.\n\n\
             use extensions::{{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest}};\n\n\
             static MANIFEST: ModuleManifest = ModuleManifest {{\n    \
                 id: ModuleId::new_static(\"{id}\"),\n    \
                 name: \"{title}\",\n    \
                 description: \"What the module brings, in a sentence\",\n    \
                 depends_on: &[],\n    \
                 info: extensions::ModuleInfo::BUILT_IN,\n\
             }};\n\n\
             #[derive(Debug, Default)]\npub struct {ty};\n\n\
             impl Module for {ty} {{\n    \
                 fn manifest(&self) -> &ModuleManifest {{\n        &MANIFEST\n    }}\n\n    \
                 fn activate(&self, _ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {{\n        \
                     // Its contributions: `ctx.contribute(…)` (a command, a view, a tool window…).\n        \
                     Ok(())\n    }}\n\
             }}\n\n\
             // Its texts: `locales/{{ro,en}}.toml`.\n\
             i18n::module_texts!();\n\n\
             #[cfg(test)]\n#[path = \"../tests/unit/lib.rs\"]\nmod tests;\n",
            title = self.title(),
        );
        let test = format!(
            "use super::*;\n\n\
             #[test]\nfn it_activates() {{\n    \
                 let mut registry = extensions::ModuleRegistry::default();\n    \
                 registry.register(Box::new({ty}));\n    \
                 let (_, reports) = registry.activate(&Default::default());\n    \
                 assert_eq!(reports[0].state, extensions::ModuleState::Active);\n    \
                 assert_eq!(reports[0].id.as_str(), \"{id}\");\n\
             }}\n"
        );
        let texts = |lang: &str| {
            format!(
                "# The module's texts (see i18n::module_texts!): its sections here, the app's in the core\n\
                 # ({lang}).\n\n[{lib}]\nname = \"{title}\"\n",
                title = self.title()
            )
        };
        vec![
            ("Cargo.toml", cargo),
            ("src/lib.rs", source),
            ("tests/unit/lib.rs", test),
            ("locales/en.toml", texts("English")),
            ("locales/ro.toml", texts("Romanian")),
            ("domain/Cargo.toml", part(&format!("{name}-domain"), &domain_doc, "")),
            ("domain/src/lib.rs", format!("//! {domain_doc}\n")),
            (
                "infra/Cargo.toml",
                part(
                    &format!("{name}-infra"),
                    &infra_doc,
                    &format!("{name}-domain.workspace = true\n"),
                ),
            ),
            ("infra/src/lib.rs", format!("//! {infra_doc}\n")),
        ]
    }

    /// Its name as words (`new-thing` → `New thing`).
    fn title(&self) -> String {
        let words = self.name.replace('-', " ");
        let mut chars = words.chars();
        chars
            .next()
            .map_or_else(String::new, |c| c.to_ascii_uppercase().to_string() + chars.as_str())
    }

    /// The workspace's manifest `root` with the module and its family's crates members and
    /// dependencies.
    pub fn workspace(&self, root: &str) -> Result<String, String> {
        let dir = self.dir();
        let member = format!("    \"{dir}\",\n");
        let mut joined = String::new();
        let mut dependencies = String::new();
        for (folder, package) in self.family() {
            joined.push_str(&format!("    \"{dir}/{folder}\",\n"));
            dependencies.push_str(&format!("{package} = {{ path = \"{dir}/{folder}\" }}\n"));
        }
        joined.push_str(&member);
        dependencies.push_str(&format!("{} = {{ path = \"{dir}\" }}\n", self.name));
        if root.contains(&member) {
            return Err(format!("{} is already a member", self.dir()));
        }
        // A package of that name already there (in another group): two keys of one name and
        // cargo reads no manifest.
        let names = [self.name.clone()].into_iter().chain(self.family().map(|(_, p)| p));
        for name in names {
            let taken = root.lines().any(|line| {
                line.split_once('=').is_some_and(|(key, _)| key.trim() == name)
                    && line.contains("path")
            });
            if taken {
                return Err(format!("a package named {name} is already in the workspace"));
            }
        }
        let members = root.find("members = [\n").ok_or("no `members = [`")? + "members = [\n".len();
        let end = root[members..].find("]\n").ok_or("`members` not closed")? + members;
        let deps = root.find("[workspace.dependencies]\n").ok_or("no [workspace.dependencies]")?;
        let deps_end = root[deps + 1..].find("\n[").map_or(root.len(), |at| deps + 1 + at + 1);
        let mut out = String::new();
        out.push_str(&root[..end]);
        out.push_str(&joined);
        // At the end of the dependencies, before the blank line closing them.
        out.push_str(root[end..deps_end].trim_end_matches('\n'));
        out.push('\n');
        out.push_str(&dependencies);
        if deps_end < root.len() {
            out.push('\n');
        }
        out.push_str(&root[deps_end..]);
        Ok(out)
    }

    /// `modules.toml`'s text `list` with the module at its end.
    pub fn listed(&self, list: &str) -> String {
        format!(
            "{}\n\n[[module]]\npackage = \"{}\"\nentry = \"{}::{}\"\n",
            list.trim_end(),
            self.name,
            self.lib(),
            self.type_name()
        )
    }
}

/// Makes module `group`/`name` under `root`.
pub fn make(root: &Path, group: &str, name: &str) -> Result<String, String> {
    let module = NewModule::new(group, name)?;
    let dir = root.join(module.dir());
    if dir.exists() {
        return Err(format!("{} exists", module.dir()));
    }
    let manifest = root.join("Cargo.toml");
    let workspace =
        module.workspace(&std::fs::read_to_string(&manifest).map_err(|e| e.to_string())?)?;
    let list_path = root.join(crate::modules_list::LIST);
    let list = std::fs::read_to_string(&list_path).map_err(|e| e.to_string())?;
    for (path, text) in module.files() {
        let at = dir.join(path);
        if let Some(parent) = at.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&at, text).map_err(|e| format!("{path}: {e}"))?;
    }
    std::fs::write(&manifest, workspace).map_err(|e| e.to_string())?;
    std::fs::write(&list_path, module.listed(&list)).map_err(|e| e.to_string())?;
    crate::modules_list::generate(root)?;
    Ok(format!("{} made; listed in {}", module.dir(), crate::modules_list::LIST))
}

#[cfg(test)]
#[path = "../tests/unit/new_module.rs"]
mod tests;
