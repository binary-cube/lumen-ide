use super::*;

/// A long line made ready: its tabs four spaces, its rows as the wrap makes them, its colors
/// covering it, and a place noted every `STEP` columns.
#[test]
fn a_line_is_made_ready_once_as_it_is_drawn() {
    let palette = Palette::dark();
    // Four columns for the tab, then 1500: one place noted past the start.
    let raw = format!("\t{}", "word ".repeat(300));
    let line = Prepared::new(&raw, (40, "rs", &palette));
    assert!(line.text.starts_with("    word"));
    let mut parts = Vec::new();
    ui_components::text_options::wrap_rows(&line.text, (40, 4), &mut parts);
    assert_eq!(line.parts, parts);
    assert_eq!(line.runs.first().map(|r| r.0.start), Some(0));
    assert_eq!(line.runs.last().map(|r| r.0.end), Some(line.text.len()));
    assert_eq!(line.columns_at, [0, STEP], "{} columns", line.text.len());
    // Not wrapped: one row, the whole line.
    let flat = Prepared::new(&raw, (0, "rs", &palette));
    assert_eq!(flat.parts.len(), 1);
    assert_eq!(flat.parts.first(), Some(&(0..flat.text.len())));
}

/// Drawing starts at the last noted place before the columns scrolled past.
#[test]
fn drawing_starts_before_what_is_in_view() {
    let palette = Palette::dark();
    let line = Prepared::new(&"x".repeat(STEP * 3 + 10), (0, "txt", &palette));
    assert_eq!(line.start_for(0), (0, 0));
    assert_eq!(line.start_for(STEP + 5), (STEP, STEP));
    assert_eq!(line.start_for(STEP * 10), (STEP * 3, STEP * 3), "past the end: the last place");
    // Wide characters take two columns: the place is the byte where the column starts.
    let wide = Prepared::new(&"界".repeat(STEP), (0, "txt", &palette));
    assert_eq!(wide.start_for(STEP).0, (STEP / 2) * "界".len());
}

/// What's kept goes with another key (rows made again, another wrap, another palette), and
/// past its bound.
#[test]
fn the_lines_kept_follow_what_they_were_made_for() {
    let palette = Palette::dark();
    let mut lines = Lines::default();
    let key = |generation| (generation, [0; 3], "rs".to_owned(), palette.clone());
    lines.follow(key(1));
    let mut made = 0;
    for _ in 0..3 {
        lines.get((0, 7), || {
            made += 1;
            Prepared::default()
        });
    }
    assert_eq!(made, 1, "made once while the key holds");
    lines.follow(key(2));
    lines.get((0, 7), || {
        made += 1;
        Prepared::default()
    });
    assert_eq!(made, 2, "made again for the new rows");
    for line in 0..MOST + 5 {
        lines.get((2, line), Prepared::default);
    }
    assert!(lines.kept.len() <= MOST);
}
