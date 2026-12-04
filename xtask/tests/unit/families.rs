use super::*;

fn crates(list: &[(&str, &str, &[&str])]) -> BTreeMap<String, Crate> {
    list.iter()
        .map(|(name, folder, deps)| {
            let deps = deps.iter().map(|d| (*d).to_owned()).collect();
            ((*name).to_owned(), Crate { folder: (*folder).to_owned(), deps })
        })
        .collect()
}

#[test]
fn a_crate_s_family_is_its_module_s_folder() {
    assert_eq!(family("modules/system/profiler").as_deref(), Some("modules/system/profiler"));
    assert_eq!(
        family("modules/system/profiler/domain").as_deref(),
        Some("modules/system/profiler")
    );
    assert_eq!(
        family("modules/ai/agents/claude/infra").as_deref(),
        Some("modules/ai/agents/claude")
    );
    assert_eq!(family("modules/http/shared/http-requests").as_deref(), Some("modules/http/shared"));
    assert_eq!(
        family("modules/project/remote-projects/infra/remote-sftp").as_deref(),
        Some("modules/project/remote-projects")
    );
    assert_eq!(family("infra/vcs/git"), None);
}

/// A module's crates may use their family, their group's shared crates and the host's zone;
/// anything else is shown.
#[test]
fn what_a_module_takes_from_outside_its_family_is_shown() {
    let all = crates(&[
        (
            "profiler",
            "modules/system/profiler",
            &["profiling", "ui-components", "profiling-collect"],
        ),
        ("profiling", "modules/system/profiler/domain", &["kernel"]),
        ("profiling-collect", "infra/system/profiling-collect", &["kernel"]),
        ("http-client", "modules/http/client", &["http-requests"]),
        ("http-requests", "modules/http/shared/http-requests", &[]),
        ("ui-components", "platform/ui/components/ui-components", &[]),
        ("kernel", "kernel", &[]),
    ]);
    let host = vec!["ui-components".to_owned(), "kernel".to_owned()];
    let told = warnings(&all, &host);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("profiler (modules/system/profiler) uses profiling-collect"));
}

/// A contracts' crate depending on the state's framework is refused.
#[test]
fn a_store_never_reaches_a_contract() {
    let all = crates(&[
        ("contracts", "platform/workbench/contracts/domain", &["reactive"]),
        ("reactive", "domain/core/reactive", &[]),
    ]);
    assert_eq!(violations(&all).len(), 1);
    let fine = crates(&[("contracts", "platform/workbench/contracts/domain", &["kernel"])]);
    assert!(violations(&fine).is_empty());
}

/// Another family's domain, infra or group's shared crate is refused; another module's own
/// crate is left to the layers.
#[test]
fn another_family_s_parts_are_refused() {
    let all = crates(&[
        ("http-client", "modules/http/client", &["profiling", "diagram-model", "profiler"]),
        ("profiling", "modules/system/profiler/domain", &[]),
        ("diagram-model", "modules/diagrams/shared/diagram-model", &[]),
        ("profiler", "modules/system/profiler", &[]),
    ]);
    let told = warnings(&all, &[]);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told.iter().any(|t| t.contains("uses profiling ")));
    assert!(told.iter().any(|t| t.contains("uses diagram-model ")));
}

/// A module without a domain or an infrastructure crate is told; one under them (several,
/// `infra/<crate>`) counts.
#[test]
fn a_module_without_its_family_s_three_is_told() {
    let all = crates(&[
        ("whole", "modules/x/whole", &[]),
        ("whole-domain", "modules/x/whole/domain", &[]),
        ("ftp", "modules/x/whole/infra/ftp", &[]),
        ("half", "modules/x/half", &[]),
        ("half-domain", "modules/x/half/domain", &[]),
    ]);
    let told = incomplete(&all, &["modules/x/whole".into(), "modules/x/half".into()]);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("crates/modules/x/half has no infra crate"), "{told:?}");
}
