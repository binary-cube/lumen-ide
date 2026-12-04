# Wrapped rows (`wrapped::WrappedRows`)

How many screen rows each line of a list takes when its lines wrap, and where each line
starts: the one mechanism behind every view that wraps text (the editor, a comparison, a
commit's diff, an HTTP response).

## Behavior

- **A new width reads nothing.** `fill` takes each line's `(rows, exact)`: one row when the
  line surely fits, else `estimate(length, columns)` (its length over the columns, marked
  estimated). A resize of a long file is a pass over numbers, never over its text.
- **Only what's shown is wrapped for real.** Before drawing, the view calls `anchor((top,
  screen), rows)`: the lines from a screen above to a screen below the view are counted with
  the view's own `rows(line)` (once each), and the returned number of rows is what the view's
  scroll moves by, so the line at the top stays under the eye when a line above it grew.
  While the scrollbar's thumb is held, the view doesn't move its scroll (the thumb says where
  it is).
- **A cursor's move settles what it crosses** (`settle(range, rows)`) before it reads rows:
  an estimate would put it on the next line's rows.
- **Edits** replace lines with `splice` and count them with `recount` (or `set` for one).
- **Nothing for nothing:** once no line is estimated, `settle` and `anchor` return at once;
  lines of no rows (folded away) are passed over by a binary search, never walked.

## Use

```rust
rows.fill(lines.iter().map(|l| estimate(l.len(), columns)));
let moved = rows.anchor((top_row, screen_rows), |line| really_wrapped(line));
if moved != 0 && !thumb_held {
    scroll = (scroll + moved as f32 * row_h).round();
}
let (line, part) = rows.at(row);
```

What a line's real rows are (tabs, hints' room, a hanging indent) is the view's: the
component knows no text.
