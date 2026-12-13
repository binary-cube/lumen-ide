//! Windows: the browsers are the ones registered under `StartMenuInternet` (the machine's,
//! then the user's), each with its name and command; the default is the one whose program
//! the `https` link's chosen program id opens with. The registry is read through a port
//! ([`Registry`]: `reg query` on Windows), so this is compiled and tested everywhere.

use browsers::picture::Picture;
use browsers::{Browser, BrowserFinder, Program, registry};

/// Where browsers register themselves.
const ROOTS: [&str; 2] =
    ["HKLM\\SOFTWARE\\Clients\\StartMenuInternet", "HKCU\\SOFTWARE\\Clients\\StartMenuInternet"];

/// The program id the user chose for `https` links.
const USER_CHOICE: &str =
    "HKCU\\Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\https\\UserChoice";

/// The registry, asked as `reg query` is: its printed answer, `None` when it has none.
pub trait Registry: Send + Sync {
    fn query(&self, args: &[&str]) -> Option<String>;
}

/// The registry through `reg.exe` (each answer within a few seconds).
#[derive(Debug, Default, Clone, Copy)]
pub struct RegExe;

/// The longest a registry query is waited for.
const QUERY_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

impl Registry for RegExe {
    fn query(&self, args: &[&str]) -> Option<String> {
        let mut words = vec!["query"];
        words.extend_from_slice(args);
        let run = process::Run::new("reg", words).timeout(QUERY_WAIT).owner("browsers");
        process::run(&run).ok().filter(process::Output::success).map(|o| o.stdout)
    }
}

/// Finds the browsers in the registry.
#[derive(Debug, Clone, Copy)]
pub struct RegistryFinder<R> {
    registry: R,
}

impl<R: Registry> RegistryFinder<R> {
    pub fn new(registry: R) -> Self {
        Self { registry }
    }

    /// The command the `https` link's chosen program opens with.
    fn default_command(&self) -> Option<String> {
        let chosen = self.registry.query(&[USER_CHOICE, "/v", "ProgId"])?;
        let keys = registry::parse_query(&chosen);
        let program_id = keys.iter().find_map(|k| k.value("ProgId"))?;
        let command_key = format!("HKCR\\{program_id}\\shell\\open\\command");
        let answer = self.registry.query(&[&command_key, "/ve"])?;
        registry::parse_query(&answer).iter().find_map(|k| k.value("").map(str::to_owned))
    }
}

impl<R: Registry> BrowserFinder for RegistryFinder<R> {
    fn installed(&self) -> Vec<Browser> {
        let found: Vec<registry::Registered> = ROOTS
            .iter()
            .filter_map(|root| self.registry.query(&[root, "/s"]))
            .flat_map(|answer| registry::browsers(&registry::parse_query(&answer)))
            .collect();
        let default_command = self.default_command();
        let default_id = default_command
            .as_deref()
            .and_then(|command| registry::default_of(&found, command))
            .map(|b| b.id.clone());
        found
            .into_iter()
            .map(|b| Browser {
                default: default_id.as_deref() == Some(b.id.as_str()),
                id: b.id,
                name: b.name,
                // A command kept as `REG_EXPAND_SZ` names its folders by variables.
                program: Program::Command(registry::expand(&b.command, |name| {
                    std::env::var(name).ok()
                })),
            })
            .collect()
    }

    /// The icon in its program's file.
    fn picture(&self, browser: &Browser) -> Option<Picture> {
        let Program::Command(command) = &browser.program else { return None };
        icon_of(std::path::Path::new(&browsers::command::program_of(command)?))
    }
}

/// The largest program read for its icon (bytes): a browser's is a few megabytes (the rest of
/// it is beside).
const LARGEST_PROGRAM: u64 = 64 << 20;

/// The icon of the program at `path`, as the system shows it.
pub(crate) fn icon_of(path: &std::path::Path) -> Option<Picture> {
    let about = std::fs::metadata(path).ok()?;
    if !about.is_file() || about.len() > LARGEST_PROGRAM {
        return None;
    }
    let image = browsers::executable::icon(&std::fs::read(path).ok()?)?;
    crate::picture_of(&image_decode::decode_fitting(&image, crate::ICON_SIDE).ok()?)
}

#[cfg(test)]
#[path = "../tests/unit/windows.rs"]
mod tests;
