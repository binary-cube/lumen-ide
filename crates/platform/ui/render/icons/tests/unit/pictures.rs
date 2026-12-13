use super::*;
use crate::Icons;
use render_api::GlyphFormat;

const RED: [u8; 4] = [255, 0, 0, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn filled(side: u32, color: [u8; 4]) -> Picture {
    Picture::new(side, color.repeat((side * side) as usize)).unwrap()
}

/// A pixel is the mean of what it covers: half red, half clear is a red half seen, never a
/// darker one.
#[test]
fn a_picture_is_scaled_by_what_each_pixel_covers() {
    assert!(Picture::new(2, vec![0; 4]).is_none() && Picture::new(0, Vec::new()).is_none());
    let half = Picture::new(2, [RED, CLEAR, RED, CLEAR].concat()).unwrap();
    assert_eq!(half.scaled(1), [255, 0, 0, 128]);
    assert_eq!(half.scaled(2), half.rgba, "as it is");
    assert_eq!(filled(10, RED).scaled(3), RED.repeat(9), "a size that doesn't divide");
    assert_eq!(filled(2, RED).scaled(5), RED.repeat(25), "larger");
}

/// A name with a picture is drawn in its own colors in every style, over a drawing of the same
/// name; another picture put there is another icon (never the old one's pixels); taken away,
/// the drawing again.
#[test]
fn a_picture_stands_for_its_name() {
    let mut icons = Icons::builtin();
    let drawing = icons.id("globe").unwrap();
    let pictures = Arc::new(Pictures::default());
    icons.register_pictures(Arc::clone(&pictures));
    assert_eq!(icons.id("globe"), Some(drawing), "none yet");
    pictures.replace([("globe", filled(8, RED)), ("found-1", filled(8, RED))]);
    let id = icons.id("globe").unwrap();
    assert!(id != drawing && Icons::is_colored(id) && icons.id("found-1").is_some());
    let drawn = icons.rasterize_key(icons.key(id, 4)).unwrap();
    assert_eq!((drawn.format, drawn.data), (GlyphFormat::Color, RED.repeat(16)));
    pictures.replace([("globe", filled(8, RED))]);
    assert_eq!(icons.id("globe"), Some(id), "the same picture: the same icon");
    assert!(icons.id("found-1").is_none());
    pictures.replace([("globe", filled(8, [0, 0, 255, 255]))]);
    assert_ne!(icons.id("globe"), Some(id));
    pictures.replace([]);
    assert_eq!(icons.id("globe"), Some(drawing));
}
