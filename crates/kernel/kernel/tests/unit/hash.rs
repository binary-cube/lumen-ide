use super::*;

/// The published FNV-1a values: the same in every run, so what's kept under them is found.
#[test]
fn hashes_are_the_published_ones() {
    assert_eq!(fnv64(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv64("a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv32(""), 2_166_136_261);
    assert_eq!(fnv32("a"), 0xe40c_292c);
}

#[test]
fn hex_is_two_lowercase_digits_a_byte() {
    assert_eq!(hex([0x00, 0x0f, 0xab, 0xff]), "000fabff");
    assert_eq!(hex([]), "");
}

#[test]
fn base64_is_standard_and_padded() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"\xff\xfe"), "//4=");
}
