use super::*;

type Glyphs = Vec<render_api::GlyphInstance>;

/// `source` drawn from x 10 up to `max_x`, fitted and as `draw_code` draws it.
fn drawn(text: &mut TextSystem, font: &Font, source: &str, max_x: f32) -> (Glyphs, Glyphs) {
    let palette = Palette::dark();
    let spec = CodeLine {
        source,
        extension: "sql",
        font,
        x: 10.0,
        baseline: 20.0,
        palette: &palette,
        max_x,
    };
    let mut fitted = render_api::Layer::default();
    draw_code_fitted(&mut fitted, text, spec);
    let mut plain = render_api::Layer::default();
    draw_code(&mut plain, text, spec);
    (fitted.glyphs, plain.glyphs)
}

/// A line that fits is drawn as `draw_code` draws it; one too long ends in "…" before
/// `max_x`, never a glyph cut by it.
#[test]
fn a_line_too_long_ends_in_dots() {
    let mut text = TextSystem::new();
    let font = Font::new(text_layout::FontFamily::Monospace, 13.0);
    let (fitted, plain) = drawn(&mut text, &font, "SELECT 1", 1000.0);
    assert_eq!(fitted, plain);
    let long = "SELECT c.name, count(o.id) AS orders FROM customers c JOIN orders o";
    let dots = text.shape_line("…", &font).glyphs[0].key;
    let advance = text.shape_line("M", &font).width;
    let max_x = 10.0 + advance * 20.5;
    let (fitted, _) = drawn(&mut text, &font, long, max_x);
    assert_eq!(fitted.last().map(|g| g.key), Some(dots), "ends in dots");
    assert!(fitted.iter().all(|g| g.origin.x + advance <= max_x + 0.5), "nothing past the end");
    assert!(fitted.len() >= 18, "as much as fits: {}", fitted.len());
}

/// A part drawn from the line's runs made once is the part drawn alone: the same pieces, in
/// the same colors and places, for every part of a wrapped line.
#[test]
fn a_part_from_runs_made_once_is_the_part_drawn_alone() {
    let mut text = TextSystem::new();
    let palette = Palette::dark();
    let font = text_layout::Font::new(text_layout::FontFamily::Monospace, 13.0);
    let source = "let total = price(\"a b\") + 42; // note $x";
    let runs = run_ranges(source, "rs", &palette);
    let line = |baseline| CodeLine {
        source,
        extension: "rs",
        font: &font,
        x: 10.0,
        baseline,
        palette: &palette,
        max_x: 10_000.0,
    };
    for part in [0..7, 7..20, 20..source.len(), 3..30, 0..source.len()] {
        let (mut alone, mut shared) = (render_api::Scene::default(), render_api::Scene::default());
        draw_code_part((alone.push_layer(None), &mut text), line(20.0), part.clone());
        draw_runs_part((shared.push_layer(None), &mut text), line(20.0), (&runs, part.clone()));
        assert_eq!(alone.layers()[0].glyphs, shared.layers()[0].glyphs, "{part:?}");
    }
}

/// The pieces are made as they're asked for: taken whole, they cover the line in order; a
/// caller stopping early leaves the rest unread (a long line's start drawn alone).
#[test]
fn the_pieces_are_made_as_they_are_asked_for() {
    let palette = Palette::dark();
    let style = code_intelligence::code_style::for_extension("rs");
    let source = "let x = f(\"a\") + 1; // end";
    let whole: Vec<(&str, Rgba)> = tokens(source, &palette, &style).collect();
    assert_eq!(whole.iter().map(|(t, _)| *t).collect::<String>(), source);
    let first: Vec<(&str, Rgba)> = tokens(source, &palette, &style).take(2).collect();
    assert_eq!(first, whole[..2]);
    // A comment line: one piece, the whole of it.
    let php = code_intelligence::code_style::CodeStyle {
        comments: &["//"],
        ..code_intelligence::code_style::CodeStyle::default()
    };
    let comment: Vec<(&str, Rgba)> = tokens("  // all of it", &palette, &php).collect();
    assert_eq!(comment.len(), 1);
}
