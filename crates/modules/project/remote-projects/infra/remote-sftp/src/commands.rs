//! The commands run on the server over SSH: quoted, the digests asked for, a file's mode restored.

use super::*;

/// What a command's output is read up to (a digest's line is short).
pub(super) const EXEC_MAX: usize = 4096;

/// `text` as one word for a POSIX shell: in single quotes, a quote in it closed, escaped
/// and opened again.
pub(super) fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The tools that compute `algo` on a POSIX server: coreutils', else Perl's `shasum`
/// (macOS, BSDs).
pub(super) fn digest_commands(algo: remote::properties::Algo) -> [String; 2] {
    use remote::properties::Algo;
    let (sum, bits) = match algo {
        Algo::Sha512 => ("sha512sum", "512"),
        Algo::Sha384 => ("sha384sum", "384"),
        Algo::Sha256 => ("sha256sum", "256"),
        Algo::Sha224 => ("sha224sum", "224"),
        Algo::Sha1 => ("sha1sum", "1"),
        Algo::Md5 => return ["md5sum".into(), "md5 -q".into()],
    };
    [sum.into(), format!("shasum -a {bits}")]
}

/// The setuid and setgid bits: a change of owner or group clears them.
pub(super) const SPECIAL_BITS: u32 = 0o6000;

/// The mode to set again after `set` on `path`: the one `special` (the last file written
/// with setuid / setgid) kept, when `set` changes its owner or group and not its mode.
pub(super) fn mode_to_restore(
    special: Option<(String, u32)>,
    path: &str,
    set: &SetProperties,
) -> Option<u32> {
    let (written, mode) = special?;
    let owners = set.owner.is_some() || set.group.is_some();
    (written == path && owners && set.mode.is_none()).then_some(mode)
}
