use super::*;

/// The margin and the shadow around the shape go, the square stays around its middle, the
/// colors are the shape's own again.
#[test]
fn a_picture_is_cut_to_its_shape() {
    let side = 8;
    let mut pixels = vec![[0u8; 4]; side * side];
    // A shape 4 wide, 2 high, half seen through at its first pixel; a shadow under it.
    for y in 3..5 {
        for x in 2..6 {
            pixels[y * side + x] = [200, 100, 0, 255];
        }
    }
    pixels[3 * side + 2] = [64, 0, 0, 128];
    pixels[6 * side + 4] = [0, 0, 0, 40];
    let cut = Picture::of_premultiplied(side, pixels.as_flattened()).unwrap();
    assert_eq!(cut.side, 4);
    let at = |x: usize, y: usize| &cut.rgba[(y * 4 + x) * 4..][..4];
    assert_eq!(at(0, 1), [127, 0, 0, 128], "its color, not premultiplied");
    assert_eq!(at(3, 2), [200, 100, 0, 255]);
    assert_eq!(at(0, 0), [0; 4], "the square around its middle");
}

#[test]
fn nothing_seen_or_a_wrong_size_is_no_picture() {
    assert!(Picture::of((2, 2), &[0; 16]).is_none());
    assert!(Picture::of((2, 2), &[255; 12]).is_none());
    assert!(Picture::of((0, 0), &[]).is_none());
    let whole = Picture::of((2, 2), &[255; 16]).unwrap();
    assert_eq!((whole.side, whole.rgba.len()), (2, 16));
    // Wider than high: square, clear above and under it.
    let wide = Picture::of((3, 1), &[255; 12]).unwrap();
    assert_eq!(wide.side, 3);
    assert_eq!(wide.rgba, [[0; 12], [255; 12], [0; 12]].concat());
}
