# Info pill and passing note (`ui_components::ds::info_pill`)

**For:** a short line of information over an area, centered at its bottom or top (an
image's size, format and bytes), and a note shown over it for a moment ("Image saved") or
until it's cleared (a failure the user should read).

**Where it's used:** the image viewer's bottom pill and its save's note.

## Anatomy

```
                 ┌────────────────────────────┐
                 │  640 × 480 · PNG · 12 KB    │   InfoPill: centered, `margin` from the edge
                 └────────────────────────────┘
                 ┌───────────────┐
                 │  Image saved   │                the note over it: holds, fades, then
                 └───────────────┘                the pill's own text again
```

## Options

**`InfoPill`** — `InfoPill::new(text)`, then:
- `.at(PillEdge::Bottom | Top)` — which edge (bottom by default);
- `.tone(PillTone::Muted | Plain | Danger)` — its text's color (muted by default);
- `.margin(logical px)` — its distance from the edge (14 by default);
- `.strength(0..=1)` — how strongly its text shows (a note fading);
- `.noted(&note, now)` — the note's text instead while it shows (a failure in the danger
  color when it was told with `fail`).

Drawn with `ds::info_pill(pen, area, &pill)`: returns its rect (empty text: nothing). Drawn
with `ds::info_pill_moving(pen, (area, &pill), &mut motion)` it moves as its text changes.

**`PillMotion`** — kept by the view beside its drawing state: the pill's width glides to the
new text's (`look::LAYOUT`), the new text appearing (`look::FADE`); the first text is shown
as it is, a new scale taken at once. `animating()` — moving, for its view's `Frames`.

**`PassingNote`** — kept by the view (in its model or beside its drawing state):
- `pass(text, now)` — shows, holds (`NOTE_HOLD`, 2.5 s, or `.holding(d)`), fades out;
- `stay(text)` — shows until cleared or replaced (muted);
- `fail(text)` — the same, in the danger color;
- `clear()`; `at(now)` — what it says and how strongly; `animating(now)` — it fades;
  `next_frame(now)` — when its view should wake.

## States and interaction

None: it's read, not used. A passing note fades in and out along the shared `anim::Fade`
(`look::FADE`); with a `PillMotion` the pill's width glides from the note to its own text
(and back), the new text appearing. Nothing moves while motion is off.

## Accessibility

The pill tells its text as a `Label` (the note's while it shows).

## Cost

One quad and one shaped line per paint. A passing note asks for nothing while it holds: its
view wakes at the hold's end and at the fade's end (`next_frame`, its `Frames::at`), and
says it moves only while it fades (`animating`, its `Frames::moving`: frames at the
animations' pace); nothing once it's gone.

## Example

```rust
// On a save: the note passes over the pill.
self.note.pass(i18n::t("image.saved"), kernel::time::now());

// Painting: the image's information, or the note over it.
let pill = ds::InfoPill::new(&info).noted(&self.note, kernel::time::now());
ds::info_pill_moving(&mut pen, (bounds, &pill), &mut self.pill);

// Its frames, at the paint's end: only while the note changes.
let now = kernel::time::now();
Frames {
    moving: self.note.animating(now) || self.pill.animating(),
    at: self.note.next_frame(now),
    loading: false,
}
.ask(ctx.scene, "image");
```

## Don't

- Draw a pill of your own over a view (a rounded quad and a text): use this one.
- Keep a message without its way out: a note that should pass is `pass`, never a text left
  until something else replaces it.
- Use it for what happened elsewhere or what must be acted on: that's a toast
  (`Notification`).
