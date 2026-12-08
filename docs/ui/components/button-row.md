# Button row (`button_row`)

A row of small icon buttons in groups, for a bar's tools: a Markdown text's formats (bold,
italic, a list, a table…), what it inserts (a link, a reference, an attachment). The owner
keeps the list (`Item { id, icon, tip, group }`, its ids its own); the row keeps only where
it drew each button and where the mouse is.

## Look

- Each button is the shared ghost button (`ds::button`, `ButtonKind::Ghost`), 26 px
  (`button_size::MEDIUM`), 2 px apart; lit while it's **on** (a format the cursor is in).
- Groups are parted by a thin vertical line (`ds::divider_vertical`, 14 px high) with 6 px
  of room on each side.
- What doesn't fit the room given isn't drawn (a narrow bar shows the first groups).

## Use

```rust
let width = ButtonRow::width(&items, &ds);
let start = (end - width).max(after_the_rest);
row.paint(&mut pen, (start, mid, end), (&items, &|id| lit.contains(&id)));
// a press: row.at(p); a menu under a button: row.rect_of(id)
// the mouse: row.hover(Some(p)) (true: redraw); its tooltip: row.tooltip_at(p, &items)
```

## Who uses it

- **A note's page's bar** (the notes module): the formats of `markdown-edit`, a reference to
  another note or page, an attachment.
