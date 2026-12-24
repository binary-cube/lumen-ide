//! Sums written as pins are: SHA-256 in hex, npm's integrities in base64.

/// `bytes` in lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    kernel::hash::hex(bytes)
}

/// `bytes` in standard base64 (with padding), as npm writes its integrities.
pub fn base64(bytes: &[u8]) -> String {
    kernel::hash::base64(bytes)
}

/// The SHA-256 of `bytes`, in hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
}

#[cfg(test)]
#[path = "../tests/unit/digest.rs"]
mod tests;
