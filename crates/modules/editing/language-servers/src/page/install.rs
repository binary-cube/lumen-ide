//! The settings' rows and buttons of a server the user installs: where it is, its progress,
//! its licence; installing and uninstalling, asked first.

use super::*;

/// The rows of a server the user installs: where it is (Install / Uninstall / its progress),
/// its licence key (a secret: set or not, never shown), the licence file offered.
pub(super) fn install_rows(
    rows: &mut Vec<SettingsRow>,
    spec: &lsp_client::spec::ServerSpec,
    scope: &SettingsScope<'_>,
) {
    let Some(install) = &spec.install else { return };
    let name = spec.name.as_str();
    let wake = scope.wake.cloned();
    let state = crate::install::state(spec);
    let error = state.error.as_deref().map(|e| tr!("settings.lsp_install_failed", reason = e));
    match (&state.found, state.installing) {
        (_, Some((received, total))) => rows.push(SettingsRow::Status {
            text: match total {
                Some(total) => tr!(
                    "settings.lsp_installing",
                    name = name,
                    version = install.version.as_str(),
                    received = size_text(received),
                    total = size_text(total)
                ),
                None => tr!(
                    "settings.lsp_installing_unknown",
                    name = name,
                    version = install.version.as_str(),
                    received = size_text(received)
                ),
            },
            button: Some(("stop-install", t("settings.lsp_install_stop"))),
        }),
        (crate::install::Found::Unknown | crate::install::Found::Looking, None) => {
            rows.push(SettingsRow::Status {
                text: tr!("settings.lsp_looking", name = name),
                button: None,
            });
        }
        (crate::install::Found::Missing, None) => {
            // npm's global folder looked in too (once: the system's npm, in the background).
            crate::install::look(spec, true, wake.clone());
            let text = error.unwrap_or_else(|| match install.size {
                Some(size) => {
                    tr!("settings.lsp_not_installed", name = name, size = size_text(size))
                }
                None => tr!("settings.lsp_not_installed_unknown", name = name),
            });
            rows.push(SettingsRow::Actions {
                text,
                buttons: vec![("install", tr!("settings.lsp_install", name = name))],
            });
        }
        (crate::install::Found::Installed(found), None) => {
            let text = match (found.ours, error) {
                (_, Some(error)) => error,
                (true, None) => {
                    tr!("settings.lsp_installed", name = name, version = found.version.as_str())
                }
                (false, None) => {
                    tr!("settings.lsp_found", name = name, version = found.version.as_str())
                }
            };
            rows.push(SettingsRow::Status {
                text,
                button: found.ours.then(|| ("uninstall", t("settings.lsp_uninstall"))),
            });
            licence_rows(rows, spec, wake.clone());
        }
    }
    let licence = install.licence_url.as_deref().unwrap_or(crate::install::REGISTRY_NOTE);
    let mut notes = vec![tr!("settings.lsp_install_note", name = name, licence = licence)];
    if let crate::install::Found::Installed(found) = &state.found {
        notes.push(tr!("settings.lsp_install_place", path = found.dir.display().to_string()));
    }
    rows.push(SettingsRow::Notes(notes));
}

/// The licence key's row of an installed server that takes one (a secret: set or not, never
/// shown), and the licence file found offered.
fn licence_rows(
    rows: &mut Vec<SettingsRow>,
    spec: &lsp_client::spec::ServerSpec,
    wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
) {
    if let Some(id) = licence_id(spec) {
        let set = crate::licence::is_set(&id, wake.clone());
        rows.push(SettingsRow::Secret {
            key: "licence",
            detail: t("settings.lsp_licence_detail"),
            label: tr!("settings.lsp_licence", name = spec.name.as_str()),
            set: set == Some(true),
            placeholder: match set {
                Some(true) => t("settings.lsp_licence_set"),
                Some(false) => t("settings.lsp_licence_hint"),
                None => t("settings.lsp_licence_reading"),
            },
        });
        if set == Some(false)
            && let Some(file) = crate::licence::licence_file()
        {
            rows.push(SettingsRow::Actions {
                text: tr!("settings.lsp_licence_found", path = file.display().to_string()),
                buttons: vec![("import-licence", t("settings.lsp_licence_use"))],
            });
        }
    }
}

/// Install asked first (its licence, what's downloaded and where); yes: installed on a
/// worker, a notification following it.
fn ask_install(
    spec: &lsp_client::spec::ServerSpec,
    install: &code_intelligence::servers::described::Install,
    wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
) -> (Question, OnYes) {
    let name = spec.name.clone();
    let dir = crate::install::installs_dir()
        .map(|d| lsp_client::install::version_dir(&d, &name, &install.version))
        .map_or_else(String::new, |d| d.display().to_string());
    let question = Question {
        title: tr!("settings.lsp_install_title", name = name.as_str()),
        message: tr!(
            "settings.lsp_install_message",
            name = name.as_str(),
            version = install.version.as_str(),
            size = install.size.map_or_else(String::new, size_text),
            licence = install.licence_url.as_deref().unwrap_or(crate::install::REGISTRY_NOTE),
            path = dir
        ),
        icon: "download",
        yes: tr!("settings.lsp_install", name = name.as_str()),
        danger: false,
        list: Vec::new(),
    };
    let spec = spec.clone();
    let then: OnYes = Box::new(move |host| {
        let id = workbench_model::NotificationId::new();
        host.notify(
            workbench_model::Notification::progress(tr!(
                "lsp.installing",
                name = spec.name.as_str()
            ))
            .with_id(id),
        );
        host.spawn(Box::new(move || {
            let outcome = crate::install::install(&spec, wake.as_deref());
            Box::new(move |host| {
                let notification = match outcome {
                    Ok(found) => workbench_model::Notification::success(tr!(
                        "lsp.installed",
                        name = spec.name.as_str(),
                        version = found.version.as_str()
                    )),
                    Err(why) => workbench_model::Notification::error(tr!(
                        "lsp.install_failed",
                        name = spec.name.as_str()
                    ))
                    .with_detail(why),
                };
                host.update_notification(notification.with_id(id));
            })
        }));
    });
    (question, then)
}

/// Uninstall asked first; yes: removed on a worker, said when done.
fn ask_uninstall(
    spec: &lsp_client::spec::ServerSpec,
    wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
) -> (Question, OnYes) {
    let name = spec.name.clone();
    let question = Question {
        title: tr!("settings.lsp_uninstall_title", name = name.as_str()),
        message: tr!("settings.lsp_uninstall_message", name = name.as_str()),
        icon: "trash",
        yes: t("settings.lsp_uninstall"),
        danger: true,
        list: Vec::new(),
    };
    let spec = spec.clone();
    let then: OnYes = Box::new(move |host| {
        host.spawn(Box::new(move || {
            let outcome = crate::install::uninstall(&spec);
            if let Some(wake) = wake {
                wake();
            }
            Box::new(move |host| {
                let notification = match outcome {
                    Ok(()) => workbench_model::Notification::success(tr!(
                        "lsp.uninstalled",
                        name = spec.name.as_str()
                    )),
                    Err(why) => workbench_model::Notification::error(tr!(
                        "lsp.uninstall_failed",
                        name = spec.name.as_str()
                    ))
                    .with_detail(why),
                };
                host.notify(notification);
            })
        }));
    });
    (question, then)
}

/// A button of a server the user installs: Install (asked first: its licence, what's
/// downloaded and where), Uninstall (asked first), Stop, the licence file taken in.
pub(super) fn press_install(
    spec: &lsp_client::spec::ServerSpec,
    action: &'static str,
    scope: &SettingsScope<'_>,
) -> Option<(Question, OnYes)> {
    let install = spec.install.clone()?;
    let name = spec.name.clone();
    let wake = scope.wake.cloned();
    match action {
        "stop-install" => {
            crate::install::stop(&name);
            None
        }
        "import-licence" => {
            let id = licence_id(spec)?;
            let file = crate::licence::licence_file()?;
            kernel::work::run("lsp-secrets", move || {
                if let Err(e) = crate::licence::import(&id, &file) {
                    tracing::warn!(error = %e, "a licence file can't be used");
                }
                crate::install::bump();
                if let Some(wake) = wake {
                    wake();
                }
            });
            None
        }
        "install" => Some(ask_install(spec, &install, wake)),
        "uninstall" => Some(ask_uninstall(spec, wake)),
        _ => None,
    }
}
