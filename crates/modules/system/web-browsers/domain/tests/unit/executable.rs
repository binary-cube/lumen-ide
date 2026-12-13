use super::*;

/// Where the resources' section is in memory, and in the file.
const MEMORY: u32 = 0x1000;
const PLACE: usize = 0x200;

/// A 64 bit program with one icon of `images`: each its side (0: 256) and its bytes.
fn program(images: &[(u8, &[u8])]) -> Vec<u8> {
    let u16s = |v: &mut Vec<u8>, n: u16| v.extend(n.to_le_bytes());
    let u32s = |v: &mut Vec<u8>, n: u32| v.extend(n.to_le_bytes());
    let mut group = Vec::new();
    for n in [0, 1, images.len() as u16] {
        u16s(&mut group, n);
    }
    for (i, (side, bytes)) in images.iter().enumerate() {
        group.extend([*side, *side, 0, 0]);
        u16s(&mut group, 1);
        u16s(&mut group, 32);
        u32s(&mut group, bytes.len() as u32);
        u16s(&mut group, i as u16 + 1);
    }
    // The tree: the kinds; the images, each its language; the group, its language.
    let folder = |v: &mut Vec<u8>, entries: &[(u32, u32)]| {
        v.extend([0; 12]);
        u16s(v, 0);
        u16s(v, entries.len() as u16);
        for (name, to) in entries {
            u32s(v, *name);
            u32s(v, *to);
        }
    };
    const SUB: u32 = 1 << 31;
    let n = images.len() as u32;
    // Sizes: the root 32, the images' folder 16 + 8n, each language's folder 24, the group's 24.
    let languages = 32 + 16 + 8 * n;
    let groups = languages + 24 * n;
    let leaves = groups + 48;
    let mut tree = Vec::new();
    folder(&mut tree, &[(IMAGE, SUB | 32), (GROUP, SUB | groups)]);
    let each: Vec<(u32, u32)> = (0..n).map(|i| (i + 1, SUB | (languages + 24 * i))).collect();
    folder(&mut tree, &each);
    (0..n).for_each(|i| folder(&mut tree, &[(1033, leaves + 16 * i)]));
    folder(&mut tree, &[(1, SUB | (groups + 24))]);
    folder(&mut tree, &[(1033, leaves + 16 * n)]);
    let mut data = leaves + 16 * (n + 1);
    let contents: Vec<&[u8]> = images.iter().map(|(_, b)| *b).chain([&group[..]]).collect();
    for bytes in &contents {
        for n in [MEMORY + data, bytes.len() as u32, 0, 0] {
            u32s(&mut tree, n);
        }
        data += bytes.len() as u32;
    }
    tree.extend(contents.concat());

    let mut file = vec![0; PLACE];
    let mut put = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, b"MZ");
    put(0x3c, &0x40u32.to_le_bytes());
    put(0x40, b"PE\0\0");
    put(0x46, &1u16.to_le_bytes());
    put(0x54, &240u16.to_le_bytes());
    put(0x58, &0x20bu16.to_le_bytes());
    put(0x58 + 112 + 16, &MEMORY.to_le_bytes());
    let section = 0x58 + 240;
    put(section + 12, &MEMORY.to_le_bytes());
    put(section + 16, &(tree.len() as u32).to_le_bytes());
    put(section + 20, &(PLACE as u32).to_le_bytes());
    file.extend(tree);
    file
}

/// The smallest image large enough, else the largest; a PNG as it is, another as an ICO file
/// of it alone.
#[test]
fn a_program_s_icon_is_the_image_that_fits() {
    let png = b"\x89PNG the large one";
    let file = program(&[(16, b"small"), (0, png), (48, b"middle")]);
    assert_eq!(icon(&file).as_deref(), Some(&png[..]));
    let file = program(&[(16, b"small"), (48, b"middle"), (32, b"other")]);
    let ico = icon(&file).unwrap();
    assert_eq!(ico[..8], [0, 0, 1, 0, 1, 0, 48, 48]);
    assert_eq!(u32_at(&ico, 14), Some(6));
    assert_eq!(u32_at(&ico, 18), Some(22), "where it starts");
    assert_eq!(&ico[22..], b"middle");
}

/// A file cut anywhere, or any byte of it another: an icon or none, never a panic.
#[test]
fn a_broken_program_has_no_icon() {
    assert!(icon(b"").is_none() && icon(b"#!/bin/sh\n").is_none());
    assert!(icon(&program(&[])).is_none(), "a group of none");
    let file = program(&[(48, b"middle")]);
    for end in 0..file.len() {
        assert!(icon(&file[..end]).is_none(), "cut at {end}");
    }
    for at in 0..file.len() {
        for value in [0, 0x7f, 0xff] {
            let mut broken = file.clone();
            broken[at] = value;
            let _ = icon(&broken);
        }
    }
}
