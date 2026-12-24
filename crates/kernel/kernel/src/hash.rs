//! Stable hashes: the same value for the same bytes in every run and every build (unlike
//! the standard hasher's random seed), for what's kept or compared across runs — a file
//! name made from a path, a key a state is kept under, a fingerprint of a text. Not for
//! security: anything hostile can collide them.

/// FNV-1a's 64-bit offset basis and prime.
const FNV64: (u64, u64) = (0xcbf2_9ce4_8422_2325, 0x0100_0000_01b3);
/// FNV-1a's 32-bit offset basis and prime.
const FNV32: (u32, u32) = (2_166_136_261, 16_777_619);

/// 64-bit FNV-1a of `bytes`.
pub fn fnv64(bytes: impl AsRef<[u8]>) -> u64 {
    bytes.as_ref().iter().fold(FNV64.0, |h, b| (h ^ u64::from(*b)).wrapping_mul(FNV64.1))
}

/// 32-bit FNV-1a of `bytes` (a choice among a few: a color for a name).
pub fn fnv32(bytes: impl AsRef<[u8]>) -> u32 {
    bytes.as_ref().iter().fold(FNV32.0, |h, b| (h ^ u32::from(*b)).wrapping_mul(FNV32.1))
}

/// `bytes` in lowercase hexadecimal (a digest, a key, a binary cell), two digits a byte.
pub fn hex(bytes: impl AsRef<[u8]>) -> String {
    use std::fmt::Write as _;
    let bytes = bytes.as_ref();
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// `bytes` in Base64: the standard alphabet, padded with `=`.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "../tests/unit/hash.rs"]
mod tests;
