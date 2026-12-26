# 0007: the background is eve's own glyph field, and the panels are glass

**Status:** accepted, 2026-12-26.

## Context

xCy asked for an animated in-app background that the user can switch on and off, and then said what they meant: the field that moves *behind the panel sections*, the one eve.xcy.cx has (`src/fx/drift.tsx`, "the ambient field"). It has to show through the cards, work in all three styles and every theme, cost nothing when it is off, and respect oxcyde's `reduce_motion`, `animations` and `lite`.

## Decision

- **The scene is a port of eve's drift field**: its glyph set and the proportions of it, its count rule (`min(cap, round(area / 420))`, `cap = clamp(round(area / 4800), 420, 1100)`), its drift speeds (up to 6 px/s across and 2.5 px/s down), its wrap margin, its 6 % of accent glyphs, its glyph change every 12 to 40 seconds, and its quieter strength (0.55) on every page but the home screen. `evo-theme/src/backdrop.rs`, pure, a function of the tick only.
- **Each glyph is a small pixel face** (3 x 5, the diamond 5 x 5) drawn as rectangles at 2, 3 or 4 logical pixels for modern, terminal and pixel, snapped to the face grid. Nothing is anti-aliased, so the field is the same kind of thing as the rest of the skin.
- **Ten ticks a second.** The scene is rebuilt once per tick however often the window is drawn, as one mesh in the background layer: one draw call whatever the number of glyphs (about 600 to 4,500 rectangles). A window that is not in focus asks for no more frames.
- **Three modes.** `Off` (the user turned it off, or `lite`): no scene, no mesh, no repaint, and the panels are solid again. `Still` (`animations` off or `reduce_motion`): one fixed frame, built once. `Live`: ten ticks a second while focused.
- **The panels are glass while a field is behind them.** Glass is `keep` of the panel colour, lifted by what it lets through (`(c - bg * (1 - keep)) / keep`), so over the plain background it is exactly the solid colour and the panel keeps its separation from the window; over a glyph it is a little brighter, which is the field showing. Panels keep 0.45, the bar and the footer 0.82, a module tile at rest 0.80 of itself.
- **The switch.** The Look page, `evevoid bg [on|off|toggle]`, the word `BG` in the command line, and a launcher action all flip one setting, `background` in evevoid's own `look.json`. It is evevoid's alone: oxcyde has no such key, and switching it never ends following oxcyde. A web link cannot flip it (`evevoid://` takes no `bg`).

## Why not

- Per-style scenes (a lattice, hex rain, a starfield): built first, thrown away when xCy said which background they meant. eve's field is the one that ties the app to the site.
- Blur behind the panels (a real frosted glass): it needs a second render pass and a blur kernel every frame, it softens the hairlines the whole look rests on, and it costs on exactly the machines that cannot afford it.
- A shader field: the glyph faces are the look; a shader would draw something else and would be one more thing the pictures could not check on every machine.

## Consequences

- Six pictures are drawn with the background off (`*-nobg.png`), so the solid look stays checked.
- `evevoid --shot` and the pictures freeze the field at a fixed time (`--at SECONDS`), so they are the same on every machine.
- The field is checked on a software Vulkan device only. How it feels at 144 Hz on a real GPU, and what ten ticks a second cost on a Zen core, are not known yet.
