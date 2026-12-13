//! Windows: a program's own icon, read from its file (`.exe`: the PE format) — the first icon
//! among its resources, the one the system shows for it — as an image file's bytes. Read as
//! data, so it's the same (and tested) on every system; the file is hostile: every place in
//! it checked, nothing walked for ever.

/// The resources' types: an icon's image, a group of them (one icon in several sizes).
const IMAGE: u32 = 3;
const GROUP: u32 = 14;

/// A folder of resources read that far (a program has hundreds at most).
const MOST: usize = 4096;

/// The side wanted (pixels): the smallest image at least this large, else the largest.
const WANTED: u32 = 96;

/// The icon of the program whose file's bytes are `file`, as an image file: a PNG, or an ICO
/// of one image. `None`: not a program, or one without an icon.
pub fn icon(file: &[u8]) -> Option<Vec<u8>> {
    let resources = Resources::of(file)?;
    let group = resources.data(GROUP, None)?;
    let count = usize::from(u16_at(group, 4)?).min(MOST);
    let image = (0..count)
        .filter_map(|i| group.get(6 + i * ENTRY..6 + (i + 1) * ENTRY))
        .max_by_key(|entry| {
            let side = side_of(entry);
            // Large enough, the smallest; else the largest. Then the most colors.
            let fit = if side >= WANTED { (1, u32::MAX - side) } else { (0, side) };
            (fit, u16_at(entry, 6))
        })?;
    let pixels = resources.data(IMAGE, Some(u32::from(u16_at(image, 12)?)))?;
    if pixels.starts_with(b"\x89PNG") {
        return Some(pixels.to_vec());
    }
    // An ICO file of it: the header, the group's entry with the image's place in the file in
    // place of its resource's id, the image.
    const HEADER: [u8; 6] = [0, 0, 1, 0, 1, 0];
    let mut ico = Vec::with_capacity(HEADER.len() + ENTRY + 2 + pixels.len());
    ico.extend(HEADER);
    ico.extend(&image[..8]);
    ico.extend(u32::try_from(pixels.len()).ok()?.to_le_bytes());
    ico.extend((HEADER.len() as u32 + ENTRY as u32 + 2).to_le_bytes());
    ico.extend(pixels);
    Some(ico)
}

/// A group's entry (bytes): its sides, its colors, its image's size and id.
const ENTRY: usize = 14;

/// An entry's side (`0`: 256).
fn side_of(entry: &[u8]) -> u32 {
    match entry.first() {
        Some(0) | None => 256,
        Some(side) => u32::from(*side),
    }
}

/// A program's resources: its file, where their section is in it and in memory.
struct Resources<'a> {
    file: &'a [u8],
    /// The program's parts: where each is in memory, its length, where it is in the file.
    sections: Vec<(u32, u32, u32)>,
    /// The resources' tree (from its root).
    tree: &'a [u8],
}

impl<'a> Resources<'a> {
    fn of(file: &'a [u8]) -> Option<Self> {
        if !file.starts_with(b"MZ") {
            return None;
        }
        let header = file.get(u32_at(file, 0x3c)? as usize..)?;
        if !header.starts_with(b"PE\0\0") {
            return None;
        }
        let optional = header.get(24..)?;
        // Its directories after the fields of a 32 or a 64 bit program; the third one's.
        let directories = match u16_at(optional, 0)? {
            0x10b => 96,
            0x20b => 112,
            _ => return None,
        };
        let root = u32_at(optional, directories + 2 * 8)?;
        let table = optional.get(usize::from(u16_at(header, 20)?)..)?;
        let sections: Vec<(u32, u32, u32)> = (0..usize::from(u16_at(header, 6)?))
            .map_while(|i| {
                let s = table.get(i * 40..(i + 1) * 40)?;
                Some((u32_at(s, 12)?, u32_at(s, 16)?, u32_at(s, 20)?))
            })
            .collect();
        let mut resources = Self { file, sections, tree: &[] };
        resources.tree = resources.from(root).filter(|_| root != 0)?;
        Some(resources)
    }

    /// The file from what's at `address` in memory, to its section's end.
    fn from(&self, address: u32) -> Option<&'a [u8]> {
        let &(start, length, place) = self
            .sections
            .iter()
            .find(|(start, length, _)| address >= *start && address - start < *length)?;
        let (skipped, place) = ((address - start) as usize, place as usize);
        let end = place.checked_add(length as usize)?.min(self.file.len());
        self.file.get(place.checked_add(skipped)?..end)
    }

    /// The bytes of the resource of `kind` known by `id` (`None`: the first), in its first
    /// language.
    fn data(&self, kind: u32, id: Option<u32>) -> Option<&'a [u8]> {
        // A tree three deep: the kinds, the resources, their languages.
        let resources = self.folder(self.child(0, Some(kind))?)?;
        let languages = self.folder(self.child(resources, id)?)?;
        let leaf = self.tree.get(self.child(languages, None)? as usize..)?;
        self.from(u32_at(leaf, 0)?)?.get(..u32_at(leaf, 4)? as usize)
    }

    /// Where in the tree the folder `entry` points at is (`None`: it's a leaf).
    fn folder(&self, entry: u32) -> Option<usize> {
        const FOLDER: u32 = 1 << 31;
        (entry & FOLDER != 0).then_some((entry & !FOLDER) as usize)
    }

    /// What the entry known by `id` (`None`: the first) of the folder at `at` points at.
    fn child(&self, at: usize, id: Option<u32>) -> Option<u32> {
        let folder = self.tree.get(at..)?;
        let count = usize::from(u16_at(folder, 12)?) + usize::from(u16_at(folder, 14)?);
        (0..count.min(MOST))
            .map_while(|i| Some((u32_at(folder, 16 + i * 8)?, u32_at(folder, 20 + i * 8)?)))
            .find(|(name, _)| id.is_none_or(|id| id == *name))
            .map(|(_, to)| to)
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*bytes.get(at..)?.first_chunk()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?))
}

#[cfg(test)]
#[path = "../tests/unit/executable.rs"]
mod tests;
