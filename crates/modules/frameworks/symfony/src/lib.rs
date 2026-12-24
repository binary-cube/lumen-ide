//! Symfony module: active only in projects that use Symfony (from `composer.json` or
//! `bin/console`). Template names — in `render('…')` and in Twig's `{% extends '…' %}`,
//! `include('…')` — are suggested from `templates/` and lead to their file; route names —
//! in `path('…')`, `url('…')`, `redirectToRoute('…')` — come from the `#[Route]`
//! attributes in `src/` and from `config/routes*.yaml`, with their path on hover; console
//! command names — in `->find('…')`, `'command' => '…'` — come from the `#[AsCommand]`
//! attributes in `src/`, with their description. Routes are found and renamed wherever
//! they're used or declared, and one used but not declared is pointed out. Services
//! (`'@id'`, `service('id')`, `$container->get('id')`), parameters (`%name%`,
//! `getParameter('name')`) and translation keys (`trans('key')`, `'key'|trans`) are
//! completed, lead to where they're declared and show their class, value or text
//! ([`catalog`]); `$container->get(X::class)` is an `X` to the PHP inference. Its model
//! follows only its own files ([`WATCHES`]), made in the background. Its `.env` files'
//! sections are Flex's `###> vendor/package ###` blocks.

// The disk and the console, as the module's infrastructure reaches them.
use fw_symfony_infra as disk;
mod catalog;
mod commands;
mod config_reference;
mod config_yaml;
mod parameters;
mod routes;
mod services;
mod translations;
mod twig;
mod yaml;

use kernel::sync::Locked;
use std::sync::{Arc, Mutex};

use code_intelligence::env::{EnvAccess, EnvFileOrder, EnvReads, EnvSections};
use code_intelligence::{
    CompletionKind, Framework, FrameworkCompletion, FrameworkContext, FrameworkName,
    FrameworkProblem, FrameworkSupport, HoverInfo, Location, ProblemLevel, Project, before_string,
    has_dependency, quoted_at, suggest,
};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use kernel::SharedMemo;

use crate::commands::Command;
use crate::routes::Route;

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("framework.symfony"),
    name: "Symfony",
    description: "The project's Twig templates, routes, console commands, services, parameters and translations: completion, go to definition, hover, Find Usages and Rename of routes, the missing ones pointed out",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "package", ..extensions::ModuleInfo::BUILT_IN },
};

/// `%env(X)%`, `%env(int:X)%` (YAML and PHP configuration), `#[Autowire(env: 'X')]` and
/// `env('X')` (PHP).
const ENV_READS: [EnvReads; 2] = [
    EnvReads::new(&["yaml", "php"], &[EnvAccess::placeholder("%env(", &[")%"])]),
    EnvReads::new(&["php"], &[EnvAccess::named("env"), EnvAccess::call("env")]),
];

#[derive(Debug, Default)]
pub struct SymfonyModule;

impl Module for SymfonyModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    /// Its folders no longer said what a project's dependencies are.
    fn deactivate(&self) {
        kernel::paths::forget(MANIFEST.id.as_str());
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // Its cache.
        kernel::paths::register_by(
            MANIFEST.id.as_str(),
            kernel::ProjectDirs { generated: &["var/cache"], ..Default::default() },
        );
        ctx.contribute::<Arc<dyn Framework>>(Arc::new(Symfony));
        // Runs the project's code: only when asked.
        ctx.contribute(workbench_model::CommandContribution {
            spec: command_model::CommandSpec {
                id: READ_REFERENCE,
                label: "Read Symfony Configuration Options",
                menu: None,
                shortcuts: &[],
            },
            icon: Some("download"),
            handler: Arc::new(config_reference::ReadReference),
        });
        // `$container->get(Mailer::class)` (PSR's and Symfony's containers) gives a `Mailer`;
        // `$container->get('mailer')`, the class its project's services say ([`SERVICES`]).
        for class in [
            "Psr\\Container\\ContainerInterface",
            "Symfony\\Component\\DependencyInjection\\ContainerInterface",
        ] {
            let rule = code_intelligence::calls::ClassArgumentCall::new(class, "get", 0);
            ctx.contribute(rule.names(SERVICES));
        }
        // Flex's recipes write their `.env` keys in blocks: `###> symfony/mailer ###` …
        // `###< symfony/mailer ###`.
        ctx.contribute(EnvSections::Fenced { open: "###> ", close: "###< ", trail: " ###" });
        // Its configuration reads variables as `%env(int:X)%` (YAML, PHP), its services as
        // `#[Autowire(env: 'X')]` and `env('X')`; it loads `.env`, `.env.local`,
        // `.env.{APP_ENV}`, `.env.{APP_ENV}.local`.
        for reads in ENV_READS {
            ctx.contribute(reads);
        }
        ctx.contribute(EnvFileOrder {
            name: "Symfony",
            markers: &["symfony.lock", "config/bundles.php"],
            files: &[".env", ".env.local", ".env.{env}", ".env.{env}.local"],
        });
        Ok(())
    }
}

#[derive(Debug)]
pub struct Symfony;

impl Framework for Symfony {
    fn id(&self) -> &'static str {
        "symfony"
    }

    fn name(&self) -> &'static str {
        "Symfony"
    }

    fn family(&self) -> Option<&'static str> {
        Some("php")
    }

    fn detect(&self, project: &Project<'_>) -> Option<String> {
        let composer = project.read_relative("composer.json").unwrap_or_default();
        if ["symfony/framework-bundle", "symfony/symfony"]
            .iter()
            .any(|d| has_dependency(&composer, d))
        {
            return Some("composer.json".into());
        }
        (project.read_relative("bin/console").is_some_and(|c| c.contains("Symfony")))
            .then(|| "bin/console".into())
    }

    fn activate(&self, _project: &Project<'_>) -> Arc<dyn FrameworkSupport> {
        Arc::new(Support::default())
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

mod support;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub use support::*;

/// What the module asks of the world outside it: the local system (the one place it's chosen).
pub(crate) const OUTSIDE: &dyn fw_symfony_domain::Outside = &fw_symfony_infra::Local;
