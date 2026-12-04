use super::*;

#[test]
fn reset_reuses_layers_without_leaking_old_content() {
    let mut scene = Scene::new(Rgba::BLACK);
    scene.push_layer(None).quad(Quad::filled(Rect::new((0.0, 0.0), (1.0, 1.0)), Rgba::WHITE));
    scene.push_layer(None);
    let capacity = scene.layers[0].quads.capacity();

    scene.reset(Rgba::WHITE);
    assert!(scene.layers().is_empty());

    let clip = Some(Rect::new((0.0, 0.0), (5.0, 5.0)));
    let layer = scene.push_layer(clip);
    assert!(layer.quads.is_empty());
    assert_eq!(layer.clip, clip);
    assert_eq!(scene.layers().len(), 1);
    assert_eq!(scene.layers[0].quads.capacity(), capacity);
    assert_eq!(scene.quad_count(), 0);
}

#[test]
fn gpu_only_images_give_up_their_pixels_once_uploaded() {
    let kept = ImageData::new(1, 1, vec![1, 2, 3, 4]);
    kept.uploaded();
    assert_eq!(kept.memory(), 4);
    let image = ImageData::gpu_only(1, 1, vec![1, 2, 3, 4]);
    assert_eq!(image.with_pixels(<[u8]>::to_vec), Some(vec![1, 2, 3, 4]));
    image.uploaded();
    assert_eq!((image.memory(), image.is_lost()), (0, false));
    // The texture freed: the owner must decode it again.
    image.evicted();
    assert!(image.is_lost() && !kept.is_lost());
}

/// The copies waiting for a renderer are the process's (every window's): the two cases run in
/// one test, in turn, since a copy let go in one is taken by the other's renderer.
#[test]
fn pending_copies_go_to_their_renderer_and_let_go_ones_to_any() {
    a_renderer_takes_only_the_copies_of_its_own_pages();
    a_copy_let_go_is_taken_by_any_renderer();
}

/// Two renderers (two windows) each take only the copies of their own pages.
fn a_renderer_takes_only_the_copies_of_its_own_pages() {
    let (mine, theirs) = (ImageData::live(), ImageData::live());
    let (my_copy, their_copy) =
        (ImageData::copy_of(&mine, 2, 2), ImageData::copy_of(&theirs, 2, 2));
    let taken = take_pending_copies(|source| *source == mine);
    assert!(taken.contains(&my_copy));
    assert!(!taken.contains(&their_copy));
    let left = take_pending_copies(|source| *source == theirs);
    assert!(left.contains(&their_copy), "kept for its own renderer");
}

/// A copy let go, or whose source was, is taken by any renderer (which drops it): never
/// kept for ever for a renderer that won't come (its window closed).
fn a_copy_let_go_is_taken_by_any_renderer() {
    let (gone, kept) = (ImageData::live(), ImageData::live());
    let of_gone = ImageData::copy_of(&gone, 2, 2);
    gone.release();
    let dropped = ImageData::copy_of(&kept, 2, 2);
    dropped.release();
    let alive = ImageData::copy_of(&kept, 2, 2);
    let taken = take_pending_copies(|_| false);
    assert!(taken.contains(&of_gone), "its source let go");
    assert!(taken.contains(&dropped), "let go itself");
    assert!(!taken.contains(&alive), "a live one, left for its renderer");
    assert!(take_pending_copies(|source| *source == kept).contains(&alive));
}
