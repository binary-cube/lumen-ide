//! Development tools for the workspace.
//!
//! `cargo xtask check-deps` enforces the dependency rules from
//! docs/plan/11-conventii-calitate.md: each crate's layer is inferred from its path,
//! and internal and external dependencies must follow the table below; then the rules read
//! in the sources (`app_sources`: the app's; `conventions`: every crate's).

mod app_icon;
mod app_sources;
mod architecture;
mod crate_folders;
mod locales;
mod module_coupling;
mod module_files;
mod modules_list;
mod new_module;
// Shared with the app's language-server downloads: one source for both.
mod anatomy;
#[allow(dead_code)]
#[path = "../../crates/platform/code/lsp/infra/lsp-client/src/assemble.rs"]
mod assemble;
mod conventions;
mod dts;
mod emoji_data;
mod families;
mod file_sizes;
mod icon_packs;
mod lsp_bundle;
mod lsp_manifest;
mod lsp_update;
#[allow(dead_code)]
#[path = "../../crates/platform/files/downloads/infra/src/paths.rs"]
mod paths;
mod php_stubs;
mod ratchets;
mod release;
mod signatures;
mod sql_data;
mod statics;
mod threads;
mod ui_conventions;
mod web_data;
mod web_engine;
mod work_census;
use std::path::Path;
use std::process::{Command, ExitCode};

use serde_json::Value;

use architecture::Architecture;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("check-deps") => match check_deps() {
            Ok(0) => {
                println!("check-deps: OK");
                ExitCode::SUCCESS
            }
            Ok(n) => {
                eprintln!("check-deps: {n} violations");
                ExitCode::FAILURE
            }
            Err(e) => {
                eprintln!("check-deps: {e}");
                ExitCode::FAILURE
            }
        },
        Some("work-census") => {
            let sources = app_sources::read_sources(&workspace_root().join("crates"));
            println!("{}", work_census::table(&work_census::take(&sources)));
            // `--write-lists`: plan 104f's lists started from the code as it is.
            if std::env::args().any(|a| a == "--write-lists") {
                for rule in threads::RULES {
                    let path = workspace_root().join(rule.listed);
                    if let Err(e) = std::fs::write(&path, threads::list_now(rule, &sources)) {
                        eprintln!("work-census: can't write {}: {e}", path.display());
                        return ExitCode::FAILURE;
                    }
                }
            }
            // `--write-ratchets`: plan 123a's lists started from the code as it is.
            if std::env::args().any(|a| a == "--write-ratchets") {
                let folder = workspace_root().join(ratchets::FOLDER);
                if let Err(e) = std::fs::create_dir_all(&folder) {
                    eprintln!("work-census: can't make {}: {e}", folder.display());
                    return ExitCode::FAILURE;
                }
                for rule in ratchets::RULES {
                    let path = folder.join(format!("{}.txt", rule.name));
                    if let Err(e) = std::fs::write(&path, ratchets::list_now(rule, &sources)) {
                        eprintln!("work-census: can't write {}: {e}", path.display());
                        return ExitCode::FAILURE;
                    }
                }
            }
            // `--lower-ratchets`: the lists brought down to the code (never up).
            if std::env::args().any(|a| a == "--lower-ratchets") {
                let folder = workspace_root().join(ratchets::FOLDER);
                for rule in ratchets::RULES {
                    let path = folder.join(format!("{}.txt", rule.name));
                    let listed =
                        ratchets::read_listed(&std::fs::read_to_string(&path).unwrap_or_default());
                    let text = ratchets::lowered(rule, &sources, &listed);
                    if let Err(e) = std::fs::write(&path, text) {
                        eprintln!("work-census: can't write {}: {e}", path.display());
                        return ExitCode::FAILURE;
                    }
                }
            }
            // `--write-signatures`: the long signatures' list started from the code as it is.
            if std::env::args().any(|a| a == "--write-signatures") {
                let path = workspace_root().join(signatures::LISTED);
                if let Err(e) = std::fs::write(&path, signatures::list_now(&sources)) {
                    eprintln!("work-census: can't write {}: {e}", path.display());
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Some("modules") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            match modules_list::generate(root) {
                Ok(done) => {
                    println!("modules: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("modules: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("new-module") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            let (group, name) = (std::env::args().nth(2), std::env::args().nth(3));
            let made = match (group, name) {
                (Some(group), Some(name)) => new_module::make(root, &group, &name),
                _ => Err("usage: cargo xtask new-module <group> <name>".into()),
            };
            match made {
                Ok(done) => {
                    println!("new-module: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("new-module: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("php-stubs") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            let pull = std::env::args().any(|a| a == "--pull");
            let update = std::env::args().any(|a| a == "--update");
            // A new version comes with a new image: updating implies pulling.
            match php_stubs::generate(root, update, pull || update) {
                Ok(done) => {
                    println!("php-stubs: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("php-stubs: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("web-data") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            match web_data::generate(root) {
                Ok(done) => {
                    println!("web-data: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("web-data: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("emoji-data") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            match emoji_data::generate(root) {
                Ok(done) => {
                    println!("emoji-data: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("emoji-data: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("sql-data") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            match sql_data::generate(root) {
                Ok(done) => {
                    println!("sql-data: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("sql-data: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("icon-packs") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            let check = std::env::args().any(|a| a == "--check");
            match icon_packs::generate(root, check) {
                Ok(done) => {
                    println!("icon-packs: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("icon-packs: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("lsp-bundle") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            let args: Vec<String> = std::env::args().collect();
            let out = flag_value(&args, "--out").map(Path::new);
            match lsp_bundle::bundle(root, flag_value(&args, "--platform"), out) {
                Ok(done) => {
                    println!("lsp-bundle:\n{done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("lsp-bundle: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("lsp-manifest") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            let check = std::env::args().any(|a| a == "--check");
            match lsp_manifest::generate(root, check) {
                Ok(done) => {
                    println!("lsp-manifest: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("lsp-manifest: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("lsp-update") => {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new("."));
            let check = std::env::args().any(|a| a == "--check");
            let major = std::env::args().any(|a| a == "--major");
            // `--root <dir>`: another copy of the workspace's packaging (a trial run).
            let args: Vec<String> = std::env::args().collect();
            let root = flag_value(&args, "--root").map_or(root, Path::new);
            match lsp_update::update(root, check, major) {
                Ok(done) => {
                    println!("lsp-update:\n{done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("lsp-update: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("icon") => match app_icon::render(
            Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new(".")),
        ) {
            Ok(dir) => {
                println!("icon: {}", dir.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("icon: {e}");
                ExitCode::FAILURE
            }
        },
        // The version a release carries (the workspace's): the workflow checks its tag by it.
        Some("release-version") => match workspace_version(&workspace_root()) {
            Ok(version) => {
                println!("{version}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("release-version: {e}");
                ExitCode::FAILURE
            }
        },
        Some("web-engine-trim") => {
            let args: Vec<String> = std::env::args().collect();
            let Some(bundle) = flag_value(&args, "--bundle") else {
                eprintln!("web-engine-trim --bundle <dir>");
                return ExitCode::FAILURE;
            };
            match web_engine::trim(Path::new(bundle)) {
                Ok(done) => {
                    println!("web-engine-trim: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("web-engine-trim: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("web-engine-package") => {
            let args: Vec<String> = std::env::args().collect();
            let value = |flag: &str| flag_value(&args, flag);
            let (Some(bundle), Some(platform)) = (value("--bundle"), value("--platform")) else {
                eprintln!("web-engine-package --bundle <dir> --platform <name> [--out <dir>]");
                return ExitCode::FAILURE;
            };
            let out = value("--out")
                .map_or_else(|| workspace_root().join("target/web-engine"), Into::into);
            let made = std::fs::create_dir_all(&out)
                .map_err(|e| e.to_string())
                .and_then(|()| web_engine::package(Path::new(bundle), platform, &out));
            match made {
                Ok(done) => {
                    println!("web-engine-package: {done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("web-engine-package: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("web-engine-manifest") => {
            let args: Vec<String> = std::env::args().collect();
            let value = |flag: &str| flag_value(&args, flag);
            let (Some(dir), Some(base_url)) = (value("--dir"), value("--base-url")) else {
                eprintln!(
                    "web-engine-manifest --dir <dir> --base-url <url> [--version <v>] \
                     [--previous <web-engine.json>] [--minimum <version>] [--relist] [--signed]"
                );
                return ExitCode::FAILURE;
            };
            let secret = std::env::var("RELEASE_SIGNING_KEY").ok();
            let ask = web_engine::ManifestAsk {
                public: pinned_downloads::signature::PUBLIC_KEY,
                dir: Path::new(dir),
                base_url,
                version: value("--version"),
                previous: value("--previous").map(Path::new),
                minimum: value("--minimum"),
                relist: args.iter().any(|a| a == "--relist"),
                secret: secret.as_deref(),
                signed: args.iter().any(|a| a == "--signed"),
            };
            match web_engine::manifest(&ask) {
                Ok(done) => {
                    println!("web-engine-manifest:\n{done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("web-engine-manifest: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("web-engine-verify") => {
            let args: Vec<String> = std::env::args().collect();
            let value = |flag: &str| flag_value(&args, flag);
            let (Some(dir), Some(version)) = (value("--dir"), value("--version")) else {
                eprintln!("web-engine-verify --dir <dir> --version <version> [--published <file>]");
                return ExitCode::FAILURE;
            };
            let published = value("--published").map(Path::new);
            let public = pinned_downloads::signature::PUBLIC_KEY;
            match web_engine::verify(public, Path::new(dir), version, published) {
                Ok(done) => {
                    println!("web-engine-verify:\n{done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("web-engine-verify: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("release-key") => {
            let root = workspace_root();
            let args: Vec<String> = std::env::args().collect();
            let out = flag_value(&args, "--out")
                .map_or_else(|| root.join("target/release-signing-key.secret"), Into::into);
            match release::make_key(&root, &out) {
                Ok(done) => {
                    println!("release-key:\n{done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("release-key: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("release-manifest") => {
            let root = workspace_root();
            let args: Vec<String> = std::env::args().collect();
            let dist = flag_value(&args, "--dist").map_or_else(|| root.join("dist"), Into::into);
            let secret = std::env::var("RELEASE_SIGNING_KEY").ok();
            let made = workspace_version(&root).and_then(|version| {
                let id = brand_id(&root)?;
                release::write_manifest(&release::ManifestAsk {
                    public: pinned_downloads::signature::PUBLIC_KEY,
                    dist: &dist,
                    id: &id,
                    version: &version,
                    date: &today(),
                    secret: secret.as_deref(),
                    signed: args.iter().any(|a| a == "--signed"),
                })
            });
            match made {
                Ok(done) => {
                    println!("release-manifest:\n{done}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("release-manifest: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!(
                "usage: cargo xtask check-deps | icon | icon-packs [--check] | lsp-bundle [--platform <p>|all] [--out <dir>] | lsp-manifest [--check] | lsp-update [--check] [--major] [--root <dir>] | php-stubs [--update] [--pull] | emoji-data | sql-data | web-data | release-version | release-key [--out <file>] | release-manifest [--dist <dir>] [--signed] | web-engine-trim --bundle <dir> | web-engine-package --bundle <dir> --platform <p> [--out <dir>] | web-engine-manifest --dir <dir> --base-url <url> [--version <v>] [--previous <file>] [--minimum <v>] [--relist] [--signed] | web-engine-verify --dir <dir> --version <v> [--published <file>]"
            );
            ExitCode::FAILURE
        }
    }
}

struct Package {
    name: String,
    layer: String,
    /// (dependency name, is path dependency)
    deps: Vec<(String, bool)>,
}

fn check_deps() -> Result<usize, String> {
    let output = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .map_err(|e| format!("can't run cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let meta: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("invalid output from cargo metadata: {e}"))?;

    let root = meta["workspace_root"].as_str().ok_or("workspace_root is missing")?;
    // The app's binary is named after `brand.toml`'s `id` (packages and scripts rely on it).
    let binary_mismatch = meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["targets"].as_array().into_iter().flatten())
        .filter(|t| t["kind"].as_array().is_some_and(|k| k.iter().any(|k| k == "bin")))
        .filter(|t| {
            t["src_path"].as_str().is_some_and(|p| p.ends_with("crates/app/app/src/main.rs"))
        })
        .any(|t| t["name"].as_str() != Some(kernel::brand::ID));
    if binary_mismatch {
        eprintln!("the app's binary isn't named `{}` (see brand.toml)", kernel::brand::ID);
    }
    let rules = Architecture::read(Path::new(root))?;
    let packages = parse_packages(&meta, Path::new(root), &rules)?;
    let brand_violations = usize::from(binary_mismatch);
    let mut violations = find_violations(&packages, &rules);
    violations.extend(app_module_references(&meta, Path::new(root)));
    violations.extend(module_coupling::violations(&module_coupling::read_sources(Path::new(root))));
    // Plan 105h: a module's files are reached only through what it contributes.
    violations.extend(module_files::violations(&module_files::read(Path::new(root))));
    violations.extend(modules_list::stale(Path::new(root)));
    let listed = std::fs::read_to_string(Path::new(root).join(statics::LISTED)).unwrap_or_default();
    let crate_sources = app_sources::read_sources(&Path::new(root).join("crates"));
    violations.extend(statics::violations(&crate_sources, &statics::read_listed(&listed)));
    let long =
        std::fs::read_to_string(Path::new(root).join(file_sizes::LISTED)).unwrap_or_default();
    violations.extend(file_sizes::violations(&crate_sources, &file_sizes::read_listed(&long)));
    // Plan 104 §7f: a module's use cases do no I/O and never reach into its views.
    violations.extend(anatomy::violations(&crate_sources));
    let signatures =
        std::fs::read_to_string(Path::new(root).join(signatures::LISTED)).unwrap_or_default();
    violations
        .extend(signatures::violations(&crate_sources, &signatures::read_listed(&signatures)));
    // Plan 123a: what the rules say shouldn't be done, counted per file, only shrinking.
    violations.extend(ratchets::all_violations(Path::new(root), &crate_sources));
    let catalogs = locales::catalogs(Path::new(root));
    violations.extend(locales::violations(&catalogs));
    let keys = locales::all_keys(&catalogs);
    violations.extend(conventions::violations(Path::new(root), kernel::brand::ID, &keys));
    violations.extend(ui_conventions::violations(Path::new(root)));
    violations.extend(crate_folders::violations(
        &crate_paths(&meta, Path::new(root)),
        &top_folders(Path::new(root)),
    ));
    let families = family_crates(&meta, Path::new(root));
    violations.extend(families::violations(&families));
    // Plan 104z: binding (104i showed them): a module takes from outside its family only the
    // host's zone.
    violations.extend(families::warnings(&families, &rules.host_zone));
    // Plan 104 (section 8.2): every module has its domain and its infrastructure crate.
    let list =
        std::fs::read_to_string(Path::new(root).join(modules_list::LIST)).unwrap_or_default();
    let modules: Vec<String> = modules_list::parse(&list)
        .unwrap_or_default()
        .iter()
        .filter_map(|m| families.get(&m.package).map(|k| k.folder.clone()))
        .collect();
    violations.extend(families::incomplete(&families, &modules));
    for v in &violations {
        eprintln!("  ✗ {v}");
    }
    let mut threads_found = 0;
    // Plan 104p: binding (a thread of its own, a module's sleep or shared state without its
    // reason, past what was listed).
    for rule in threads::RULES {
        let listed = std::fs::read_to_string(Path::new(root).join(rule.listed)).unwrap_or_default();
        let found = threads::warnings(rule, &crate_sources, &threads::read_listed(&listed));
        for v in &found {
            eprintln!("  ✗ {v}");
        }
        threads_found += found.len();
    }
    Ok(violations.len() + brand_violations + threads_found)
}

/// The workspace's packages under `crates/`: their folders (from `crates/`, with `/`) and
/// their names.
fn crate_paths(meta: &Value, root: &Path) -> Vec<(String, String)> {
    let crates = root.join("crates");
    meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let manifest = Path::new(p["manifest_path"].as_str()?);
            let folder = manifest.parent()?.strip_prefix(&crates).ok()?;
            let folder = folder.to_string_lossy().replace('\\', "/");
            Some((folder, p["name"].as_str()?.to_owned()))
        })
        .collect()
}

/// Every crate under `crates/` by name: its folder and its path dependencies (normal ones).
fn family_crates(meta: &Value, root: &Path) -> std::collections::BTreeMap<String, families::Crate> {
    let crates = root.join("crates");
    meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let manifest = Path::new(p["manifest_path"].as_str()?);
            let folder = manifest.parent()?.strip_prefix(&crates).ok()?;
            let deps = p["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|d| d["kind"].is_null() && d["path"].is_string())
                .filter_map(|d| d["name"].as_str().map(str::to_owned))
                .collect();
            let folder = folder.to_string_lossy().replace('\\', "/");
            Some((p["name"].as_str()?.to_owned(), families::Crate { folder, deps }))
        })
        .collect()
}

/// The folders `crates/` holds.
fn top_folders(root: &Path) -> Vec<String> {
    std::fs::read_dir(root.join("crates"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// The rules over the app's sources (`app_sources`): the modules' names, commands and
/// threads, and the workbench's adapters.
fn app_module_references(meta: &Value, root: &Path) -> Vec<String> {
    // The modules' library names (`project_tree`).
    let modules: Vec<String> = meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| {
            p["manifest_path"]
                .as_str()
                .is_some_and(|m| m.replace('\\', "/").contains("/crates/modules/"))
        })
        .flat_map(|p| p["targets"].as_array().into_iter().flatten())
        .filter(|t| t["kind"].as_array().is_some_and(|k| k.iter().any(|k| k == "lib")))
        .filter_map(|t| t["name"].as_str().map(|n| n.replace('-', "_")))
        .collect();
    let sources = app_sources::read_sources(&root.join("crates/app/app/src"));
    let names = app_sources::ModuleNames::read(&root.join("crates/modules"));
    let mut found = app_sources::violations(&sources, &modules, &names);
    let tests = app_sources::read_sources(&root.join("crates/app/app/tests"));
    found.extend(app_sources::test_violations(&tests, &modules));
    found
}

fn parse_packages(meta: &Value, root: &Path, rules: &Architecture) -> Result<Vec<Package>, String> {
    let mut packages = Vec::new();
    for pkg in meta["packages"].as_array().ok_or("packages is missing")? {
        let name = pkg["name"].as_str().unwrap_or_default().to_owned();
        let manifest = Path::new(pkg["manifest_path"].as_str().unwrap_or_default());
        let rel_dir = manifest
            .parent()
            .and_then(|dir| dir.strip_prefix(root).ok())
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .ok_or_else(|| format!("{name}: a path outside the workspace"))?;
        let layer = rules
            .layer_of(&rel_dir)
            .ok_or_else(|| format!("{name} ({rel_dir}): in no layer of architecture.toml"))?
            .name
            .clone();
        let deps = pkg["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            // Normal dependencies only; dev/build dependencies are unrestricted (e.g. proptest).
            .filter(|d| d["kind"].is_null())
            .map(|d| (d["name"].as_str().unwrap_or_default().to_owned(), d["path"].is_string()))
            .collect();
        packages.push(Package { name, layer, deps });
    }
    Ok(packages)
}

fn find_violations(packages: &[Package], rules: &Architecture) -> Vec<String> {
    let layer_of = |name: &str| packages.iter().find(|p| p.name == name).map(|p| p.layer.as_str());
    let mut violations = Vec::new();

    for pkg in packages {
        let layer = rules.layer(&pkg.layer);
        for (dep, is_path) in &pkg.deps {
            // The app's own screens change often: only the app builds on them (modules use
            // `ui-components`), so changing a screen recompiles only the app.
            if *dep == rules.app_screens && !rules.app_screens_users.contains(&pkg.layer) {
                violations.push(format!(
                    "{} ({}) may not depend on {dep} (the app's screens): use ui-components",
                    pkg.name, pkg.layer
                ));
                continue;
            }
            match (is_path, layer_of(dep)) {
                (true, Some(dep_layer)) => {
                    if layer
                        .and_then(|l| l.may_use.as_ref())
                        .is_some_and(|allowed| !allowed.iter().any(|a| a == dep_layer))
                    {
                        violations.push(format!(
                            "{} ({}) may not depend on {dep} ({dep_layer})",
                            pkg.name, pkg.layer
                        ));
                    } else if pkg.layer == "module"
                        && dep_layer == "infra"
                        && !rules.module_may_use(&pkg.name, dep)
                    {
                        violations.push(format!(
                            "{} (module) may not depend on {dep}: not in the modules' \
                             infrastructure in architecture.toml",
                            pkg.name
                        ));
                    }
                }
                _ => {
                    if layer
                        .and_then(|l| l.external.as_ref())
                        .is_some_and(|allowed| !allowed.contains(dep))
                    {
                        violations.push(format!(
                            "{} ({}): external dependency `{dep}` isn't allowed",
                            pkg.name, pkg.layer
                        ));
                    }
                }
            }
        }
    }
    violations
}

#[cfg(test)]
#[path = "../tests/unit/bin.rs"]
mod tests;

/// The value after `flag` among `args`; `None` when the flag or its value is missing, or the
/// value is empty (a workflow's input left empty reads as not given).
fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let found = args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
    found.map(String::as_str).filter(|value| !value.is_empty())
}

/// The workspace's folder (the one above `xtask`).
fn workspace_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new(".")).to_path_buf()
}

/// `[workspace.package] version` of the workspace's `Cargo.toml`.
fn workspace_version(root: &Path) -> Result<String, String> {
    let text =
        std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| format!("Cargo.toml: {e}"))?;
    let doc: toml::Table = text.parse().map_err(|e| format!("Cargo.toml: {e}"))?;
    doc.get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "no [workspace.package] version in Cargo.toml".into())
}

/// The app's `id` in `brand.toml` (its files are named by it).
fn brand_id(root: &Path) -> Result<String, String> {
    let text =
        std::fs::read_to_string(root.join("brand.toml")).map_err(|e| format!("brand.toml: {e}"))?;
    let doc: toml::Table = text.parse().map_err(|e| format!("brand.toml: {e}"))?;
    doc.get("id")
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "no id in brand.toml".into())
}

/// Today's date (UTC), `YYYY-MM-DD`.
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    civil_date(i64::try_from(secs / 86_400).unwrap_or(0))
}

/// The date `days` after 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
