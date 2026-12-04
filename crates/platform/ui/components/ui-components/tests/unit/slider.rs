use super::*;
use crate::ds::Ctx;
use render_api::Layer;
use text_layout::TextSystem;

#[test]
fn a_click_picks_the_nearest_stop() {
    let icons = &icons::Icons::builtin();
    let palette = Palette::dark();
    let ctx = Ctx::new(&palette, 1.0);
    let mut layer = Layer::default();
    let mut text = TextSystem::new();
    let style = SliderStyle::from_palette(&palette);
    let area = slider(
        &mut Pen { layer: &mut layer, text: &mut text, icons, ds: &ctx },
        SliderSpec {
            x: 0.0,
            top: 0.0,
            width: 216.0,
            labels: &["1", "2", "4", "8"],
            current: 1,
            hovered: false,
            style: &style,
        },
    );
    // Four stops, evenly from the thumb's half-width to the end.
    assert_eq!(area.stops, vec![8.0, 75.0, 141.0, 208.0]);
    assert_eq!(area.nearest(0.0), Some(0));
    assert_eq!(area.nearest(100.0), Some(1));
    assert_eq!(area.nearest(120.0), Some(2));
    assert_eq!(area.nearest(500.0), Some(3));
    assert!(area.rect.contains(kernel::Point::new(141.0, 30.0)), "the labels take clicks too");
    // Never wider than its style says.
    let wide = slider(
        &mut Pen { layer: &mut layer, text: &mut text, icons, ds: &ctx },
        SliderSpec {
            x: 0.0,
            top: 0.0,
            width: 2000.0,
            labels: &["a", "b"],
            current: 0,
            hovered: true,
            style: &style,
        },
    );
    assert_eq!(wide.rect.size.width, 360.0);
    // Customized: no values under it, only as tall as its thumb.
    let compact = SliderStyle { labels: false, ticks: false, ..style };
    let area = slider(
        &mut Pen { layer: &mut layer, text: &mut text, icons, ds: &ctx },
        SliderSpec {
            x: 0.0,
            top: 0.0,
            width: 200.0,
            labels: &["a", "b"],
            current: 1,
            hovered: false,
            style: &compact,
        },
    );
    assert_eq!(area.rect.size.height, height(&compact));
    assert_eq!(height(&compact), 20.0);
}

/// To a screen reader: a slider, its stop as its value and its place among the stops.
#[test]
fn a_slider_tells_its_stop() {
    let icons = &icons::Icons::builtin();
    let palette = Palette::dark();
    let ctx = Ctx::new(&palette, 1.0);
    let style = SliderStyle::from_palette(&palette);
    let recording = ui_kit::access::begin();
    slider(
        &mut Pen { layer: &mut Layer::default(), text: &mut TextSystem::new(), icons, ds: &ctx },
        SliderSpec {
            x: 0.0,
            top: 0.0,
            width: 300.0,
            labels: &["low", "mid", "high"],
            current: 1,
            hovered: false,
            style: &style,
        },
    );
    let frame = recording.take();
    let s =
        frame.nodes().iter().find(|n| n.role == ui_kit::access::Role::Slider).expect("the slider");
    assert_eq!((s.value.as_deref(), s.place.index, s.place.count), (Some("mid"), Some(1), Some(3)));
}
