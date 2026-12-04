use std::path::{Path, PathBuf};

use serde_json::json;

use super::*;
use code_intelligence::servers::samples::{JSON, PER_OS, VTSLS};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lsp-spec-{name}-{}", std::process::id()));
    kernel::scratch::remove_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn placeholders_are_replaced() {
    let places = Places {
        lsp: Some("/app/lsp".into()),
        node: Some("/app/lsp/node/22/bin/node".into()),
        php: Some("/app/lsp/php/8/php".into()),
        server: Some("/app/lsp/servers/vtsls/1".into()),
        root: "/work/shop".into(),
        cache: Some("/work/shop/.data/lsp/vtsls".into()),
        data: None,
        max_memory: 3072,
    };
    assert_eq!(
        substitute("${server}/bin/x.js ${root} ${unknown}", &places),
        "/app/lsp/servers/vtsls/1/bin/x.js /work/shop ${unknown}"
    );
    // The bundled folder as a URI (a schema given by URL).
    assert_eq!(
        substitute("${server-uri}/schemas/cargo.json", &places),
        "file:///app/lsp/servers/vtsls/1/schemas/cargo.json"
    );
    let spaced = Places { server: Some("/Program Files/lsp/taplo".into()), ..places.clone() };
    assert_eq!(substitute("${server-uri}", &spaced), "file:///Program%20Files/lsp/taplo");
    let settings =
        json!({"a": "${max-memory}", "b": ["--max-old-space-size=${max-memory}"], "c": 1});
    assert_eq!(
        substitute_json(&settings, &places),
        json!({"a": 3072, "b": ["--max-old-space-size=3072"], "c": 1})
    );
}

#[test]
fn a_server_needing_the_bundle_says_what_is_missing() {
    let vtsls = &parse(VTSLS, "m").unwrap()[0];
    let none = Places { root: "/w".into(), max_memory: 1024, ..Places::default() };
    assert_eq!(vtsls.launch(&none), Err(Missing::Bundle));
    let dir = temp_dir("missing");
    let mut places = Places { lsp: Some(dir.clone()), node: Some(dir.join("node")), ..none };
    assert_eq!(vtsls.launch(&places), Err(Missing::Node));
    std::fs::write(dir.join("node"), "").unwrap();
    places.server = Some(dir.join("servers/vtsls"));
    assert_eq!(vtsls.launch(&places), Err(Missing::Server("vtsls".into())));
    std::fs::create_dir_all(dir.join("servers/vtsls")).unwrap();
    let launch = vtsls.launch(&places).unwrap();
    assert_eq!(launch.program, dir.join("node").into_os_string());
    assert_eq!(launch.args[1], "--stdio");
    assert_eq!(launch.env, vec![("NODE_OPTIONS".into(), "--max-old-space-size=1024".into())]);
    assert_eq!(launch.settings["typescript"]["tsserver"]["maxTsServerMemory"], json!(1024));
    kernel::scratch::remove_all(&dir);
}

#[test]
fn a_program_is_found_absolute_in_the_bundle_or_missing() {
    let dir = temp_dir("program");
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("bin/own-server"), "").unwrap();
    let mut spec = parse(
        "[[language-servers]]\nname = \"own\"\nlanguages = [\"a\"]\ncommand = \"bin/own-server\"",
        "user",
    )
    .unwrap()
    .remove(0);
    let places =
        Places { lsp: Some(dir.clone()), root: dir.clone(), max_memory: 1, ..Places::default() };
    assert_eq!(spec.launch(&places).unwrap().program, dir.join("bin/own-server").into_os_string());
    spec.command = dir.join("bin/own-server").to_string_lossy().into_owned();
    assert!(spec.launch(&Places::default()).is_ok());
    spec.command = "no-such-language-server-anywhere".into();
    assert_eq!(
        spec.launch(&places),
        Err(Missing::Program("no-such-language-server-anywhere".into()))
    );
    kernel::scratch::remove_all(&dir);
}

#[test]
fn a_root_is_the_nearest_folder_with_a_marker_within_the_project() {
    let dir = temp_dir("root");
    std::fs::create_dir_all(dir.join("packages/a/src")).unwrap();
    std::fs::write(dir.join("packages/a/tsconfig.json"), "{}").unwrap();
    let markers = vec!["tsconfig.json".to_owned()];
    let file = dir.join("packages/a/src/main.ts");
    assert_eq!(root_for(&file, &markers, &dir), dir.join("packages/a"));
    // No marker: the project's root.
    assert_eq!(root_for(&dir.join("x/y.ts"), &markers, &dir), dir);
    assert_eq!(root_for(&file, &[], &dir), dir);
    // A marker above the project doesn't count.
    let inner = dir.join("packages/a/src");
    assert_eq!(root_for(&inner.join("b.ts"), &markers, &inner), inner);
    kernel::scratch::remove_all(&dir);
}

#[test]
fn contents_are_files_in_their_folders_only() {
    let dir = temp_dir("contents");
    std::fs::create_dir_all(dir.join("web")).unwrap();
    std::fs::write(dir.join("node"), "").unwrap();
    let json = &parse(JSON, "m").unwrap()[0];
    let places = Places {
        lsp: Some(dir.clone()),
        node: Some(dir.join("node")),
        server: Some(dir.join("web")),
        root: dir.clone(),
        cache: None,
        data: None,
        max_memory: 1,
        ..Places::default()
    };
    let launch = json.launch(&places).unwrap();
    let schemas = dir.join("web").join("schemas");
    assert_eq!(
        launch.contents,
        vec![("https://json.schemastore.org/".to_owned(), schemas.clone())]
    );
    let file = |url: &str| content_file(&launch.contents, url);
    assert_eq!(
        file("https://json.schemastore.org/package.json"),
        Some(schemas.join("package.json"))
    );
    assert_eq!(
        file("https://json.schemastore.org/a/b.json?x=1#/definitions/c"),
        Some(schemas.join("a").join("b.json"))
    );
    for refused in [
        "https://json.schemastore.org/",
        "https://json.schemastore.org/../secret.json",
        "https://json.schemastore.org/a//b.json",
        "https://json.schemastore.org/a\\..\\b.json",
        "https://json.schemastore.org/C:/x.json",
        "https://example.com/package.json",
        "http://json.schemastore.org/package.json",
    ] {
        assert_eq!(file(refused), None, "{refused}");
    }
    kernel::scratch::remove_all(&dir);
}

#[test]
fn notifications_to_send_once_initialized_are_read() {
    let text = "[[language-servers]]\nname = \"y\"\nlanguages = [\"yaml\"]\ncommand = \"y\"\non-initialized = [\"yaml/registerContentRequest\"]\n";
    let spec = &parse(text, "m").unwrap()[0];
    assert_eq!(spec.on_initialized, ["yaml/registerContentRequest"]);
    let places = Places { root: "/w".into(), ..Places::default() };
    let dir = temp_dir("on-initialized");
    let program = dir.join("y");
    std::fs::write(&program, "").unwrap();
    let spec = ServerSpec { command: program.to_string_lossy().into_owned(), ..spec.clone() };
    assert_eq!(spec.launch(&places).unwrap().on_initialized, ["yaml/registerContentRequest"]);
    kernel::scratch::remove_all(&dir);
}

const NATIVE: &str = r#"
[[language-servers]]
name = "clangd"
languages = ["c", "cpp"]
bundle = "clangd"
command = "${server}/bin/clangd"
args = ["--log=error"]
env = { XDG_CACHE_HOME = "${cache}" }
"#;

#[test]
fn a_servers_own_folder_is_in_the_projects_data_folder() {
    let root = Path::new("/work/shop");
    let dir = cache_dir(root, "lua-language-server");
    assert_eq!(dir, root.join(kernel::brand::PROJECT_DIR).join("lsp/lua-language-server"));
    // A user's server named anyhow stays one folder inside it.
    for name in ["../x", "a/b", "..", "c:\\d"] {
        let dir = cache_dir(root, name);
        assert_eq!(dir.parent().unwrap(), root.join(kernel::brand::PROJECT_DIR).join("lsp"));
        assert!(!dir.file_name().unwrap().to_string_lossy().contains(['/', '\\', ':']));
    }
}

#[test]
fn the_cache_placeholder_is_its_folder_made_only_when_named() {
    let dir = temp_dir("native");
    std::fs::create_dir_all(dir.join("servers/clangd/bin")).unwrap();
    let program = if cfg!(windows) { "clangd.exe" } else { "clangd" };
    std::fs::write(dir.join("servers/clangd/bin").join(program), "").unwrap();
    let cache = dir.join("project/.data/lsp/clangd");
    let places = Places {
        lsp: Some(dir.clone()),
        server: Some(dir.join("servers/clangd")),
        root: dir.join("project"),
        cache: Some(cache.clone()),
        data: None,
        max_memory: 1024,
        ..Places::default()
    };
    let clangd = &parse(NATIVE, "lang.cpp").unwrap()[0];
    let launch = clangd.launch(&places).unwrap();
    // `${server}/bin/clangd` is `clangd.exe` on Windows (compared as paths: `/` and `\\`
    // are both separators there).
    let expected = dir.join("servers/clangd/bin").join(program);
    assert_eq!(Path::new(&launch.program), expected.as_path());
    assert_eq!(launch.env, vec![("XDG_CACHE_HOME".into(), cache.clone().into_os_string())]);
    assert_eq!(launch.cache, Some(cache));
    // A server that doesn't name it has none to make.
    let vtsls = &parse(VTSLS, "m").unwrap()[1];
    let none = Places { cache: Some(dir.join("unused")), ..places };
    assert_eq!(
        vtsls.launch(&none).map(|l| l.cache),
        Err(Missing::Program("typescript-language-server".into()))
    );
    kernel::scratch::remove_all(&dir);
}

#[test]
fn a_program_without_its_extension_is_found_with_exe_only_on_windows() {
    let dir = temp_dir("exe");
    std::fs::write(dir.join("tool.exe"), "").unwrap();
    let text = "[[language-servers]]\nname = \"t\"\nlanguages = [\"c\"]\ncommand = \"tool\"\n";
    let spec = &parse(text, "m").unwrap()[0];
    let places = Places { lsp: Some(dir.clone()), root: dir.clone(), ..Places::default() };
    let found = spec.launch(&places).map(|l| l.program);
    if cfg!(windows) {
        assert_eq!(found, Ok(dir.join("tool.exe").into_os_string()));
    } else {
        assert!(found.is_err(), "{found:?}");
    }
    kernel::scratch::remove_all(&dir);
}

#[test]
fn completion_kinds_are_checked_when_read() {
    let with = |kinds: &str| {
        parse(
            &format!(
                "[[language-servers]]\nname = \"s\"\nlanguages = [\"css\"]\ncommand = \"s\"\ncompletion-kinds = {{ {kinds} }}\n"
            ),
            "m",
        )
    };
    let spec = &with("property = \"attribute\"").unwrap()[0];
    let places = Places { root: "/w".into(), ..Places::default() };
    let kinds = spec.launch(&places).map(|l| l.completion_kinds);
    if let Ok(kinds) = kinds {
        assert_eq!(kinds.of(10), code_intelligence::CompletionKind::Attribute);
    }
    assert!(with("propertee = \"attribute\"").unwrap_err().contains("propertee"));
    assert!(with("property = \"atribute\"").unwrap_err().contains("atribute"));
}

#[test]
fn the_php_placeholder_is_the_bundled_php() {
    let dir = temp_dir("php");
    std::fs::create_dir_all(dir.join("servers/phpish")).unwrap();
    std::fs::write(dir.join("php"), "").unwrap();
    let spec = &parse_for(PER_OS, "m", "windows").unwrap()[0];
    let places = Places {
        lsp: Some(dir.clone()),
        server: Some(dir.join("servers/phpish")),
        root: dir.clone(),
        ..Places::default()
    };
    // Without it, it can't start.
    assert_eq!(spec.launch(&places), Err(Missing::Php));
    let with = Places { php: Some(dir.join("php")), ..places };
    let launch = spec.launch(&with).unwrap();
    assert_eq!(launch.program, dir.join("php").into_os_string());
    assert_eq!(launch.transport, Transport::Tcp);
    // The port is chosen at each start: still named.
    assert!(launch.args[2].to_string_lossy().ends_with(":${port}"));
    kernel::scratch::remove_all(&dir);
}

/// A server the user installs (npm's package, pinned): its own folder per project and for
/// every project, a licence key from the secrets.
const INSTALLED: &str = r#"
[[language-servers]]
name = "intelephense"
languages = ["php"]
command = "${node}"
args = ["--max-old-space-size=${max-memory}", "${server}/lib/intelephense.js", "--stdio"]
secret-options = { licenceKey = "intelephense-licence" }

[language-servers.install]
npm = "intelephense"
version = "1.18.5"
integrity = "sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=="
program = "intelephense"
entry = "lib/intelephense.js"

[language-servers.initialization-options]
storagePath = "${cache}"
globalStoragePath = "${data}"
"#;

#[test]
fn an_installed_server_starts_from_its_folder_or_says_it_isnt_installed() {
    let intelephense = parse(INSTALLED, "test").unwrap().remove(0);
    let dir = kernel::Scratch::new("spec-installed");
    std::fs::create_dir_all(dir.join("lsp/node")).unwrap();
    let node = dir.join("lsp/node/node");
    std::fs::write(&node, "").unwrap();
    let places = Places {
        lsp: Some(dir.join("lsp")),
        node: Some(node.clone()),
        root: dir.join("project"),
        cache: Some(dir.join("project/.data/lsp/intelephense")),
        data: Some(dir.join("data/intelephense")),
        max_memory: 2048,
        ..Places::default()
    };
    assert_eq!(intelephense.launch(&places), Err(Missing::NotInstalled("intelephense".into())));
    let package = dir.join("installed/intelephense/1.18.5");
    std::fs::create_dir_all(package.join("lib")).unwrap();
    let with = Places { server: Some(package.clone()), ..places };
    let launch = intelephense.launch(&with).unwrap();
    assert_eq!(launch.program, node.into_os_string());
    let args: Vec<String> = launch.args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(args[0], "--max-old-space-size=2048");
    assert_eq!(args[1], format!("{}/lib/intelephense.js", package.to_string_lossy()));
    assert_eq!(args[2], "--stdio");
    // Its index per project, its licence's activation for every project.
    let options = &launch.initialization_options;
    assert_eq!(
        options["storagePath"],
        json!(dir.join("project/.data/lsp/intelephense").to_string_lossy())
    );
    assert_eq!(
        options["globalStoragePath"],
        json!(dir.join("data/intelephense").to_string_lossy())
    );
    assert_eq!(launch.data, Some(dir.join("data/intelephense")));
    assert!(launch.cache.is_some());
    assert_eq!(
        launch.secret_options,
        [("licenceKey".to_owned(), "intelephense-licence".to_owned())]
    );
    // Without the app's Node, nothing (it's always run by ours).
    let no_node = Places { node: None, ..with };
    assert_eq!(intelephense.launch(&no_node), Err(Missing::Node));
}

#[test]
fn a_server_is_told_what_was_excluded_beside_what_it_lists() {
    let toml = r#"
        [[language-servers]]
        name = "s"
        languages = ["php"]
        command = "/bin/sh"
        excluded-paths = { setting = "s.files.exclude", option = "paths", pattern = "**/{path}/**" }
        [language-servers.settings.s.files]
        exclude = ["**/.git/**"]
    "#;
    // A program there on every system: this test's own.
    let exe = toml::Value::String(std::env::current_exe().unwrap().display().to_string());
    let toml = toml.replace("\"/bin/sh\"", &exe.to_string());
    let server = parse(&toml, "test").unwrap().remove(0);
    let launch = server.launch(&Places::default()).unwrap();
    let told = launch.excluding(&server, &["var/old".to_owned()]);
    assert_eq!(
        told.settings["s"]["files"]["exclude"],
        serde_json::json!(["**/.git/**", "**/var/old/**"])
    );
    assert_eq!(launch.excluding(&server, &[]).settings, launch.settings);
}
