//! The `viewer-image` module's infrastructure: an image file decoded (fitting a side, an SVG
//! drawn at it), turned and written back, its size read. The port ([`ImageDisk`]) sits here
//! with its adapter: its types are the shared decoder's (`image-decode`, infrastructure).

use std::io;
use std::path::Path;

use image_decode::{Decoded, Transform};

/// The disk as the image's model reaches it.
pub trait ImageDisk: Send + Sync + std::fmt::Debug {
    /// `path` decoded to fit `side` (an SVG drawn at it).
    fn decode(&self, path: &Path, at: (u32, bool)) -> io::Result<Decoded>;
    /// `path` read, turned by `transform` and written back: its new size.
    fn save(&self, path: &Path, transform: Transform) -> io::Result<u64>;
    /// `path`'s size in bytes (0: not known).
    fn size(&self, path: &Path) -> u64;
}

/// The local disk.
#[derive(Debug, Default)]
pub struct LocalImages;

impl ImageDisk for LocalImages {
    fn decode(&self, path: &Path, (side, svg): (u32, bool)) -> io::Result<Decoded> {
        if svg {
            image_decode::load_svg_at_side(path, side)
        } else {
            image_decode::load_fitting(path, side)
        }
    }

    fn save(&self, path: &Path, transform: Transform) -> io::Result<u64> {
        image_decode::save_transformed(path, transform)?;
        Ok(self.size(path))
    }

    fn size(&self, path: &Path) -> u64 {
        std::fs::metadata(path).map_or(0, |m| m.len())
    }
}
