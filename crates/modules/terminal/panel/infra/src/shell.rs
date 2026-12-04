//! The shell a terminal starts: its environment (colors, the prompt themed, the project's history), the system's shells probed.

use super::*;

/// GNU `ls`'s colors (`LS_COLORS`) on the ANSI colors — the theme's: folders blue and bold,
/// links cyan, programs green, sockets / pipes / devices as usual.
pub(super) const LS_COLORS: &str =
    "di=1;34:ln=36:so=35:pi=33:ex=32:bd=34;46:cd=34;43:su=30;41:sg=30;46:tw=30;42:ow=34;42";

/// BSD `ls`'s (macOS), the same: folders bold blue, links cyan, programs green.
pub(super) const LSCOLORS: &str = "ExGxfxdxCxegedabagacad";

/// The shell's environment: the profile's, then what a terminal app gives it — the terminal
/// (`TERM`, `COLORTERM`, its name and version), colors on (`CLICOLOR`, `LS_COLORS`,
/// `LSCOLORS`), a UTF-8 locale (Unix) — each only if neither the profile nor the user's
/// environment (`set`: is that variable set in the app's) has it already.
pub fn shell_env(
    profile: &std::collections::HashMap<String, String>,
    set: &dyn Fn(&str) -> bool,
) -> std::collections::HashMap<String, String> {
    let mut env = profile.clone();
    let mut give = |key: &str, value: &str| {
        if !env.contains_key(key) && !set(key) {
            env.insert(key.into(), value.into());
        }
    };
    give("COLORTERM", "truecolor");
    give("TERM_PROGRAM_VERSION", kernel::brand::version());
    give("CLICOLOR", "1");
    give("LS_COLORS", LS_COLORS);
    give("LSCOLORS", LSCOLORS);
    // Started from the Finder / a desktop launcher, the app may have no locale: the shell
    // would show accented letters as `?`.
    if cfg!(unix) && !["LANG", "LC_ALL", "LC_CTYPE"].iter().any(|k| env.contains_key(*k) || set(k))
    {
        env.insert("LANG".into(), "en_US.UTF-8".into());
    }
    // The terminal's own: always ours (the app's environment may come from another one).
    env.entry("TERM".into()).or_insert_with(|| "xterm-256color".into());
    env.entry("TERM_PROGRAM".into()).or_insert_with(|| kernel::brand::NAME.into());
    env
}

/// The system, as the shell detection asks it.
pub(super) struct SystemProbe;

impl ShellProbe for SystemProbe {
    fn platform(&self) -> Platform {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::MacOs
        } else {
            Platform::Linux
        }
    }

    fn login_shell(&self) -> Option<String> {
        std::env::var("SHELL").ok().filter(|s| !s.is_empty())
    }

    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).is_file()
    }

    fn which(&self, program: &str) -> Option<String> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|dir| dir.join(program))
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned())
    }
}

/// How a tab starts the shell chosen (by its id; `""` or one gone: the default), in `cwd`.
/// None found: the system's default, as the PTY picks it.
pub fn profile(shell: &str, cwd: Option<std::path::PathBuf>) -> ShellProfile {
    match terminal_session::shells::chosen(shells(), shell) {
        Some(shell) => shell.profile(cwd),
        None => ShellProfile { name: "Local".into(), cwd, ..Default::default() },
    }
}

/// `profile` with the prompt in the theme's colors (`terminal_session::prompt`), its startup
/// files written in a folder of the app's in the user's own cache (never a temp folder other
/// users share: the shell runs what's there); unchanged for a shell it doesn't know, or when
/// they can't be written.
pub fn themed_prompt(profile: &ShellProfile) -> ShellProfile {
    let Some(cache) = files::places::cache_dir() else { return profile.clone() };
    let dir = cache.join("terminal-prompt");
    // As the shell reads it (Git Bash too: forward slashes).
    let shown = dir.to_string_lossy().replace('\\', "/");
    let user_zdotdir = std::env::var("ZDOTDIR").ok().filter(|d| !d.is_empty());
    let Some(themed) = terminal_session::prompt::themed(profile, &shown, user_zdotdir.as_deref())
    else {
        return profile.clone();
    };
    let written = std::fs::create_dir_all(&dir).and_then(|()| {
        themed.files.iter().try_for_each(|(name, text)| std::fs::write(dir.join(name), text))
    });
    match written {
        Ok(()) => themed.profile,
        Err(e) => {
            tracing::warn!(error = %e, "the prompt's files can't be written");
            profile.clone()
        }
    }
}

/// `profile` keeping the commands typed in the project at `root` apart (its own history file,
/// in the app's data folder: `terminal-history/<the project's key>/`, made only for the
/// user); unchanged for a shell that keeps none of its own, or when it can't be made.
pub fn project_history(profile: &ShellProfile, root: &std::path::Path) -> ShellProfile {
    use terminal_session::shell_history as history;
    let Some(program) = profile.program.as_deref() else { return profile.clone() };
    let kind = history::kind(program);
    let key = history::project_key(&root.to_string_lossy());
    let file = match history::file_name(kind) {
        Some(name) => {
            let Some(data) = files::places::data_dir() else { return profile.clone() };
            let dir = data.join("terminal-history").join(&key);
            let file = dir.join(name);
            if let Err(e) = private_file(&dir, &file) {
                tracing::warn!(error = %e, "the project's shell history can't be made");
                return profile.clone();
            }
            file.to_string_lossy().into_owned()
        }
        None => String::new(),
    };
    let wslenv = std::env::var("WSLENV").ok();
    let Some(moved) = history::per_project(profile, (&file, &key, wslenv.as_deref())) else {
        return profile.clone();
    };
    // zsh: named last, after the system's files and the user's (macOS's `/etc/zshrc` sets
    // its own `HISTFILE`): through startup files of the app's.
    if kind != history::Kind::Zsh {
        return moved;
    }
    let Some(cache) = files::places::cache_dir() else { return moved };
    let dir = cache.join("terminal-history-zsh");
    let user_zdotdir = std::env::var("ZDOTDIR").ok().filter(|d| !d.is_empty());
    let shown = dir.to_string_lossy().into_owned();
    let Some(wrapped) =
        terminal_session::prompt::zsh_history_only(&moved, &shown, user_zdotdir.as_deref())
    else {
        return moved;
    };
    let written = std::fs::create_dir_all(&dir).and_then(|()| {
        wrapped.files.iter().try_for_each(|(name, text)| std::fs::write(dir.join(name), text))
    });
    match written {
        Ok(()) => wrapped.profile,
        Err(e) => {
            tracing::warn!(error = %e, "zsh's startup files for the project's history can't be written");
            moved
        }
    }
}

/// `file` in `dir`, both made if missing, for this user only (as `~/.bash_history`).
pub(super) fn private_file(dir: &std::path::Path, file: &std::path::Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(0o600);
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    options.open(file).map(drop)
}
