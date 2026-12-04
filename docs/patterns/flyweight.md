# Flyweight

## Intent

Share the parts of many small objects that are the same, so that memory grows with the
number of distinct values rather than with the number of uses.

## The problem it solves

A screen of text draws thousands of glyphs, most of them the same few letters in the same
font and size; a tree shows the same icon on hundreds of rows. Rasterizing or storing each
occurrence separately wastes memory and time.

## When not to use it

When values are rarely repeated, the lookup table costs more than it saves. A shared cache
needs a bound and a way to purge it, or it grows for ever; and shared values must be
immutable.

## In Rust

A map from a small key (a `Copy` id, a hash) to an `Arc<T>` or to a slot in a texture; the
users hold the key, not the value. Interned handles (`struct IconId(u16)`) make the key
cheap to copy and compare.

```rust
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlyphKey { pub ch: char, pub size: u16 }

pub struct Bitmap(pub Vec<u8>);

#[derive(Default)]
pub struct Glyphs {
    made: HashMap<GlyphKey, Arc<Bitmap>>,
}

impl Glyphs {
    /// Made once per distinct key, shared by every use.
    pub fn get(&mut self, key: GlyphKey) -> Arc<Bitmap> {
        self.made
            .entry(key)
            .or_insert_with(|| Arc::new(Bitmap(vec![0; usize::from(key.size)])))
            .clone()
    }
}
```

## In this project

- `GlyphAtlas` in `crates/platform/ui/render/render-wgpu/src/atlas.rs`: each glyph,
  keyed by `GlyphKey`, is rasterized once into a shared texture; every occurrence on screen
  draws from the same place.
- `LineCache` in `crates/platform/ui/render/text-layout/src/lib.rs`: shaped lines kept per
  font in a `kernel::GenerationalCache` as `Arc<ShapedLine>`, so the same text in the same
  font is shaped once; bounded and purgeable.
- `Icons` and `IconId(u16)` in `crates/platform/ui/render/icons/src/lib.rs`: an icon is
  registered once and referred to by a small id.

## Related patterns

- [Composite](composite.md): its leaves are often flyweights.
- [Prototype](prototype.md): copies instead of sharing.
- [Proxy](proxy.md): a cached value behind a handle.
- [Singleton](singleton.md): a cache is owned by whoever draws, not made global.
