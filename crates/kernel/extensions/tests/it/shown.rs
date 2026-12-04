//! A kind declared as shown (`extensions::shows!`): a hidden module's let go, the others
//! kept; a kind not declared stays whoever gave it.

use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest, ModuleRegistry};

#[derive(Debug, PartialEq)]
struct Button(&'static str);
extensions::shows!(Button);

#[derive(Debug, PartialEq)]
struct Answer(&'static str);

struct Giving(ModuleManifest);

impl Module for Giving {
    fn manifest(&self) -> &ModuleManifest {
        &self.0
    }
    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute(Button(self.0.name));
        ctx.contribute(Answer(self.0.name));
        Ok(())
    }
}

fn manifest(id: &'static str) -> ModuleManifest {
    ModuleManifest {
        id: ModuleId::new_static(id),
        name: id,
        description: "",
        depends_on: &[],
        info: extensions::ModuleInfo::BUILT_IN,
    }
}

#[test]
fn a_hidden_module_s_shown_kinds_go() {
    let mut registry = ModuleRegistry::default();
    registry.register(Box::new(Giving(manifest("shown"))));
    registry.register(Box::new(Giving(manifest("hidden"))));
    let (mut contributions, _) = registry.activate(&Default::default());
    let gone = contributions.drop_shown(|id| id.as_str() == "hidden");
    assert_eq!(gone, 1);
    assert_eq!(contributions.take::<Button>(), [Button("shown")]);
    assert_eq!(contributions.take::<Answer>().len(), 2, "not a shown kind: kept");
}
