# Side scroll (`ui_components::side_scroll`)

**For:** a row wider than its room (a path's folders, a strip of chips) that scrolls
sideways without a bar. The wheel over it moves it, a vertical wheel too, and it never goes
past an end. Each edge that hides something is a curtain the row slides under: whole at the
edge, eased out inward, a chevron on it, no chip (the shared [scroll hints](scroll-hints.md)). It is not the scrollbar: nothing shows that it
scrolls but those hints.

**Where it's used:** the folder sizes' path.

## Anatomy

```
 ┌──────────────────────────────────────────────┐
 │▓▓<▒… › runs › 01a2…ddf › tasks › attempts › 1│  its end shown first; the start faded
 └──────────────────────────────────────────────┘
```

## Use

| Call | Does |
|---|---|
| `lay(room, content)` | at each paint: its room and its row's width; gives the row's start (whole pixels). Draw in a layer clipped to `room` |
| `shown(r)` | a piece's rect cut to the room (`None`: scrolled away): what a click finds |
| `hints(scene, (icons, ctx), background)` | the curtains and their chevrons, in a layer of their own over the row's text |
| `wheel(p, (dx, dy))` | the view's wheel at the pointer: `None` when it isn't the row's (not over it, nothing hidden), so the view scrolls what else it has |
| `to_end()` | a new row (a folder gone into, measured again): shown from its end again |

## States and interaction

- It starts at its end and keeps to it while it's there, so a row made longer still shows
  its end. Scrolled back, it stays where it was put until `to_end`.
- The wheel's larger axis moves it; a trackpad's sideways swipe and a mouse's wheel both
  work.
- No bar and no drag: a row this short needs none.
