//! An application's icon as read from the system: its pixels, the empty margin around its
//! shape cut (the systems leave one; at a button's size it would make the icon tiny).

/// A square picture: `side` pixels each way, RGBA8, not premultiplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub side: u32,
    pub rgba: Vec<u8>,
}

/// Below this an alpha is a shadow or nothing: not the icon's shape.
const SEEN: u8 = 128;

impl Picture {
    /// The picture of `width` × `height` pixels (RGBA8, not premultiplied), cut to the square
    /// around its shape. `None`: not that many pixels, or nothing seen.
    pub fn of((width, height): (usize, usize), rgba: &[u8]) -> Option<Self> {
        let (pixels, rest) = rgba.as_chunks::<4>();
        if pixels.len() != width.checked_mul(height)? || !rest.is_empty() {
            return None;
        }
        let seen = |x: usize, y: usize| pixels[y * width + x][3] >= SEEN;
        let columns = |x: &usize| (0..height).any(|y| seen(*x, y));
        let rows = |y: &usize| (0..width).any(|x| seen(x, *y));
        let (left, right) = ((0..width).find(columns)?, (0..width).rev().find(columns)?);
        let (top, bottom) = ((0..height).find(rows)?, (0..height).rev().find(rows)?);
        let (across, down) = (right - left + 1, bottom - top + 1);
        let side = across.max(down);
        // The shape in the square's middle: what's around it there is the picture's own (its
        // shadow), clear past the picture's edge.
        let from =
            |start: usize, length: usize, at: usize| (start + at).checked_sub((side - length) / 2);
        let mut cut = Vec::with_capacity(side * side * 4);
        for y in 0..side {
            for x in 0..side {
                let own = from(left, across, x)
                    .zip(from(top, down, y))
                    .filter(|(x, y)| *x < width && *y < height)
                    .map_or([0; 4], |(x, y)| pixels[y * width + x]);
                cut.extend(own);
            }
        }
        Some(Self { side: u32::try_from(side).ok()?, rgba: cut })
    }

    /// [`Self::of`] for `side`² pixels `premultiplied` by their alpha (as a system draws them).
    pub fn of_premultiplied(side: usize, premultiplied: &[u8]) -> Option<Self> {
        let straight: Vec<u8> = premultiplied
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| {
                let own = |c: u8| match a {
                    0 => 0,
                    a => (u16::from(c) * 255 / u16::from(a)).min(255) as u8,
                };
                [own(r), own(g), own(b), a]
            })
            .collect();
        Self::of((side, side), &straight)
    }
}

#[cfg(test)]
#[path = "../tests/unit/picture.rs"]
mod tests;
