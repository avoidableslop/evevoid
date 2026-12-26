# 0009: the lit layer

**Status:** accepted, 2026-12-26.

## Context

After stage 1 xCy looked at the app next to eve.xcy.cx and said the new look was "very bleak and dumb" against the old one, and asked for the vibrant, crisp, cool style of the original. Rendering both side by side and measuring them showed why. The site is a true black floor (`#000`) with panels at `#060606`, steps of `#131313` and `#232323` edges, and a mono face everywhere; every panel has a `// 01 TITLE` header with a faint wash of its domain's colour, every figure sits in a `:: LABEL` tile with a corner wash in what it says (green for a bid, red for an ask), and each part of the site has its own accent: market mint, industry amber, intel violet, war coral. evevoid had a floor at `#0a0b0e`, panels at `#121215`, cards at `#18181b` (a grey step three to five times as bright as the site's), flat tiles, one accent on everything, sans body text and cards twice the size. The xcyOS themes are not the problem: the web look is close to the `phosphor` theme, and the rebuilt pages now read well in all fifteen.

## Decision

- **A lit layer over any dark theme** (`evo-ui/src/vivid.rs`). `lit` pulls the floor, panel, surface and code colours towards black by fixed factors (0.22, 0.50, 0.55, 0.40; 0.78 for the highest surface; 0.80 for the edge) so the steps keep their order and their gaps shrink, the way `#000 · #060606 · #131313` do. A panel is told from the floor by its edge and its tint, not by being grey. Light themes are not touched. The colours that carry meaning (text, accent, ok, warn, err) are never touched.
- **A colour for each part of the app.** `Domain` (home, ops, market, industry, intel, war, you) comes from the module's group. `for_domain` rebuilds the look with the domain's accent through the ordinary `Settings.accent` path, so everything that already reads the accent (frames, marks, selected rows, focus) follows; Home and Ops keep the theme's own. The page look is built only when the domain or the settings change.
- **Washes, on whole pixels.** `Cv::wash` draws a rectangle whose corners carry their own colour; the edges are snapped like every other box and only the colour inside runs. Panel headers, KPI tiles, tabs and the depth chart use it. Nothing is anti-aliased.
- **Panel grammar of the site.** `head` (`// 01 TITLE note … count`), `kpi` (`:: LABEL`, a 22 px figure in its colour, a corner wash and a bar on the left), `nav_tab` (code and name, lit by its domain), small spaced capitals (`spaced`) for labels, a UTC clock, a status dot in the footer.
- **The home screen is the site's console**: three boot lines, the wordmark, a console panel with `try` chips and the command-line button, and the module index in compact cards: ordinal, code, name, a `native` or `web` tag, the description and the module's wave.
- **The wave is eve's** (`evo-core::wave`): FNV-1a over the UTF-16 units, xorshift32, glyphs `_ ‾ / \`, checked on 408 cases from `wave.ts`. It is drawn as pixel lines rather than as glyphs.
- **Crisper text.** Every glyph is placed on a whole pixel in every style (`subpixel_binning` off). Spacing is a hair less even; the faces are visibly sharper at these sizes.
- **The desk's charts**: depth with a gradient fill, a bright outline joined between steps and a quiet grid; history as candles (this day's average against the day before: green up, red down; wicks low to high), volume tinted by direction, the last day outlined; the book's depth bars as a gradient with a rule along the foot, so the figures stay clear.

## Why not

- Changing the default theme to `phosphor`. It is the closest to the site, but the default follows oxcyde (noir) and that is xCy's to change.
- A second set of palettes for the web look: the lit layer works on whichever theme is on, so all fifteen keep working.
- Shaders or blur for the glow: the washes are four vertex colours, the frame stays on the software Vulkan device in the gate, and the pictures stay deterministic.

## Consequences

- All 56 golden pictures were redrawn; they are the review of this change.
- Nothing here can be tuned against a real display from the sandbox: contrast was measured on the pictures, and the readability guard and high contrast still apply on top.
- A way back to plain xcyOS surfaces (a switch on the Look page) is not built. It is one boolean in `page_look` if wanted.
