use super::*;

/// Where Composer installs: `config.vendor-dir` as `composer.json` writes it (relative, its
/// `./` and slashes made plain); nothing when it doesn't say, says `vendor`, or names a
/// folder outside the project.
#[test]
fn composer_s_vendor_dir_is_read_from_its_file() {
    let with =
        |dir: &str| format!(r#"{{"name": "shop/app", "config": {{"vendor-dir": "{dir}"}}}}"#);
    assert_eq!(composer_vendor_dir(&with("lib/composer")), ["lib/composer"]);
    assert_eq!(composer_vendor_dir(&with("./deps/")), ["deps"]);
    assert_eq!(composer_vendor_dir(&with("deps\\\\php")), ["deps/php"]);
    assert!(composer_vendor_dir(&with("vendor")).is_empty(), "the fixed name already");
    assert!(composer_vendor_dir(&with("../shared/vendor")).is_empty(), "outside the project");
    assert!(composer_vendor_dir(&with("/opt/vendor")).is_empty());
    assert!(composer_vendor_dir(r#"{"name": "shop/app"}"#).is_empty(), "not said");
    assert!(composer_vendor_dir("{ not json").is_empty());
}

/// The load's class-giving calls, each once wherever it repeats (two frameworks giving the
/// same one, apart), in their order.
#[test]
fn the_load_s_calls_are_each_once() {
    use code_intelligence::calls::ClassArgumentCall;
    const GET: ClassArgumentCall = ClassArgumentCall::new("App\\Box", "get", 0);
    const MAKE: ClassArgumentCall = ClassArgumentCall::new("App\\Box", "make", 0);
    let mut loaded = extensions::Loaded::default();
    for (module, call) in [("framework.a", GET), ("framework.b", MAKE), ("framework.c", GET)] {
        loaded.add(extensions::ModuleId::new_static(module), call);
    }
    let joined = Joined::default();
    let _ = joined.0.set(std::sync::Arc::new(loaded));
    assert_eq!(joined.calls(), vec![GET, MAKE]);
}

mod servers {
    //! Its language servers' description (`SERVERS`), read with the contract's own rules:
    //! phpactor everywhere (the built-in engine by default on Windows, phpactor over a port
    //! there), intelephense installed by the user.
    use super::*;
    use code_intelligence::servers::described;
    use serde_json::json;

    #[test]
    fn the_php_modules_description_is_read() {
        let text = SERVERS.toml;
        for os in described::OSES {
            let phpactor = described::parse_for(text, SERVERS.module, os)
                .unwrap()
                .into_iter()
                .find(|s| s.name == "phpactor")
                .unwrap();
            assert_eq!(phpactor.languages, ["php"]);
            let windows = os == "windows";
            // The built-in engine by default only on Windows, phpactor over a port there.
            assert_eq!(
                phpactor.default_engine() == code_intelligence::servers::Engine::BuiltIn,
                windows
            );
            assert_eq!(phpactor.transport == described::Transport::Tcp, windows);
            assert_eq!(phpactor.args.iter().any(|a| a.contains("${port}")), windows);
            // What the built-in engine keeps: the union of suggestions, its rename, its
            // diagnostics.
            let kept = code_intelligence::servers::Kept::from_names(
                phpactor.built_in.iter().map(String::as_str),
            );
            assert!(kept.completion && kept.rename && kept.diagnostics && !kept.deprecated);
            // No php.ini of the machine's; its own watchers off (the client's events).
            assert_eq!(phpactor.args[0], "-n");
            let options = &phpactor.initialization_options;
            assert_eq!(options["indexer.enabled_watchers"], json!(["lsp"]));
            assert_eq!(options["language_server.diagnostic_outsource"], json!(false));
            assert!(phpactor.watches("src/Model/User.php"));
        }
    }

    #[test]
    fn intelephense_is_described_as_installed_by_the_user() {
        let text = SERVERS.toml;
        for os in described::OSES {
            let servers = described::parse_for(text, SERVERS.module, os).unwrap();
            let names: Vec<&str> = servers.iter().map(|s| s.name.as_str()).collect();
            // intelephense first (the default once installed, plan 43j), phpactor after it.
            assert_eq!(names, ["intelephense", "phpactor"]);
            let intelephense = &servers[0];
            // Never bundled: installed from npm's registry, pinned, its SHA-512 pinned.
            assert_eq!(intelephense.bundle, None);
            let install = intelephense.install.as_ref().unwrap();
            assert_eq!(install.npm, "intelephense");
            assert!(install.integrity.starts_with("sha512-") && install.integrity.len() > 80);
            assert_eq!(install.entry, "lib/intelephense.js");
            assert_eq!(install.program.as_deref(), Some("intelephense"));
            assert!(!install.version.is_empty() && install.size.is_some());
            // Its default where it's offered: the server on every OS (phpactor's is the
            // built-in engine's on Windows: intelephense, once installed, answers there).
            assert_eq!(intelephense.default_engine(), code_intelligence::servers::Engine::Server);
            assert_eq!(intelephense.transport, described::Transport::Stdio);
            // Its licence key from the secrets; its notifications shown.
            assert_eq!(
                intelephense.secret_options.get("licenceKey").map(String::as_str),
                Some("intelephense-licence")
            );
            assert!(intelephense.show_messages);
            // The built-in engine keeps its suggestions and diagnostics; Rename / Find Usages
            // only through its capabilities (a licence's).
            let kept = code_intelligence::servers::Kept::from_names(
                intelephense.built_in.iter().map(String::as_str),
            );
            assert!(kept.completion && kept.diagnostics && !kept.rename);
            assert_eq!(intelephense.settings["intelephense"]["telemetry"]["enabled"], json!(false));
            let excluded =
                intelephense.settings["intelephense"]["files"]["exclude"].as_array().unwrap();
            assert!(excluded.iter().any(|e| e == "**/vendor/**/{Tests,tests}/**"));
            assert!(excluded.iter().any(|e| e == "**/storage/framework/views/**"));
        }
    }
}
