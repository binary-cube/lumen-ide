# Template preview (`template_preview`)

A code template as it would be put: its text with the variables already filled in, colored
by its language's words (`code_tokens`, nothing parsed), its places outlined in the accent as
the editor outlines them while Tab goes through, and — when asked — their order written on
the margin. It keeps nothing: drawn from what it's given.

## Look

- The code font at the palette's size; a tab drawn as 4 spaces; a line at least 16 px high.
- A place: the accent at 12 % with an edge at 55 %, 2 px corners (the editor's own look).
- Numbered: a 22 px margin holding, on the line where a place starts, its number (the first
  Tab goes to 1), in the accent.
- More lines than `most_lines`: the last one shown is "…".

## Use

```rust
let shown = Shown { text, places: &places, extension: "html", most_lines: 14, numbered: false };
let (w, h) = template_preview::size(text_system, (palette, scale), &shown);
template_preview::paint(layer, text_system, ((palette, scale, opacity), &shown, rect));
```

## Who uses it

- **The completion list's card** beside a template (`ui-workbench`'s `completion_preview`).
- **The code templates' manager** (the code templates module): the chosen template's preview,
  numbered.
