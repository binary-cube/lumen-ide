# Project rail (`ui_components::project_rail`)

**For:** the projects sharing one window: squares with their initials, one under the other,
at the top of the left strip. One is on screen, a click shows another. With a single project
it takes no room and the strip is as it always was.

**Where it's used:** the app's left strip, in the project panel's button's place.

## Anatomy

```
 ┌────┐
 │ AB◂│  ringed: the one on screen
 │ CD●│  a dot: something waits for you there
 │ EF │
 │ GH │  more than four: a curtain with an arrow where some are hidden
 │ ⌄  │
 │ +  │  opens a project in this window
 │────│
```

## Use

| Call | Does |
|---|---|
| `set(projects, add_tip)` | this window's projects by their places (none: it isn't there) |
| `lay(strip, scale)` | at each paint: gives the height it takes at the strip's top (0: none) |
| `press` / `drag` / `release` | the mouse; `release` says what was asked (`RailEvent`) |
| `cancel` | the square held put back: Esc, the window left |
| `add_at`, `project_at` | the "+" or a project's square under the mouse (a right click's menu) |
| `hover`, `wheel`, `tip_at` | the highlight, the scroll, the tooltip (the project's name) |
| `paint`, `paint_dragged` | the rail; the card under the mouse, drawn over everything |

What a module offers there is a `ProjectRailProvider`: the "+"'s command and tooltip, a
square's menu and what its rows do. Without one contributed, projects don't share windows.

## States and interaction

- Up to `VISIBLE` (4) squares are seen, fewer in a short window; the wheel over them scrolls
  the rest, without a bar ([scroll hints](scroll-hints.md)). The one on screen is brought in
  view when it changes.
- A click acts when the mouse is let go, so a press can become a drag.
- Dragged along the rail, a line shows the place it takes; let go away from the rail it
  leaves the window (`Out`), let go just beside it, it goes back.
- Each square is told to a screen reader as a tab, with its project's name, chosen or not.
