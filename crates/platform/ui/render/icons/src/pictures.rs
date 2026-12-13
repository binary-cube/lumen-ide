//! Pictures used as icons: what a module finds at run time (an installed application's own
//! icon), under names of its own, drawn in their own colors wherever an icon of that name is
//! asked for — never redrawn in the interface's style, as our drawings are.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

/// A square picture: `side` pixels each way, RGBA8, not premultiplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    side: u32,
    rgba: Vec<u8>,
}

impl Picture {
    /// `None`: not `side`² pixels, or none.
    pub fn new(side: u32, rgba: Vec<u8>) -> Option<Self> {
        let wanted = (side as usize).checked_pow(2)?.checked_mul(4)?;
        (side > 0 && rgba.len() == wanted).then_some(Self { side, rgba })
    }

    /// Drawn `size` pixels each way (RGBA8, not premultiplied): each pixel the mean of what it
    /// covers, weighted by how much, so a small one stays clean.
    pub fn scaled(&self, size: u32) -> Vec<u8> {
        let side = self.side as usize;
        let step = self.side as f32 / size.max(1) as f32;
        // What each pixel of a row (or a column) covers: the source's pixels, and how much.
        let spans: Vec<Vec<(usize, f32)>> = (0..size)
            .map(|i| {
                let (from, to) = (i as f32 * step, (i + 1) as f32 * step);
                let last = (to.ceil() as usize).min(side);
                (from as usize..last)
                    .map(|p| (p, (to.min((p + 1) as f32) - from.max(p as f32)).max(0.0)))
                    .collect()
            })
            .collect();
        let mut out = Vec::with_capacity((size as usize).saturating_pow(2) * 4);
        for rows in &spans {
            for columns in &spans {
                let (mut color, mut alpha, mut weight) = ([0.0f32; 3], 0.0f32, 0.0f32);
                for &(y, wy) in rows {
                    for &(x, wx) in columns {
                        let at = (y * side + x) * 4;
                        let Some(p) = self.rgba.get(at..at + 4) else { continue };
                        let (w, a) = (wx * wy, f32::from(p[3]));
                        for (sum, c) in color.iter_mut().zip(p) {
                            *sum += f32::from(*c) * a * w;
                        }
                        alpha += a * w;
                        weight += w;
                    }
                }
                let of = |sum: f32, by: f32| if by > 0.0 { (sum / by).round() as u8 } else { 0 };
                out.extend(color.map(|c| of(c, alpha)));
                out.push(of(alpha, weight));
            }
        }
        out
    }
}

/// A module's pictures by name, shared with the app's icons (a contribution: `Arc<Pictures>`):
/// the module puts them in as it finds them, from any thread.
#[derive(Debug, Default)]
pub struct Pictures {
    kept: RwLock<HashMap<&'static str, Arc<Picture>>>,
    /// There are some (an icon's name is looked for here only then).
    any: AtomicBool,
}

impl Pictures {
    /// These instead of the ones before (the ones unchanged kept as they are).
    pub fn replace(&self, pictures: impl IntoIterator<Item = (&'static str, Picture)>) {
        let Ok(mut kept) = self.kept.write() else { return };
        let before = std::mem::take(&mut *kept);
        *kept = pictures
            .into_iter()
            .map(|(name, picture)| {
                let same = before.get(name).filter(|old| ***old == picture).cloned();
                (name, same.unwrap_or_else(|| Arc::new(picture)))
            })
            .collect();
        self.any.store(!kept.is_empty(), Ordering::Release);
    }

    pub(crate) fn get(&self, name: &str) -> Option<Arc<Picture>> {
        if !self.any.load(Ordering::Acquire) {
            return None;
        }
        self.kept.read().ok()?.get(name).cloned()
    }
}

#[cfg(test)]
#[path = "../tests/unit/pictures.rs"]
mod tests;
