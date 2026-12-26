# Changelog

## Unreleased: stage 1, market core, the market desk and the xcyOS integration

- **The lit layer** (`evo-ui/src/vivid.rs`, ADR 0009): xCy found the new look "bleak" next to eve.xcy.cx. Measured side by side, the surfaces were three to five times as grey as the site's, one accent was on everything and the tiles were flat. Now: a near-black floor on every dark theme, a colour for each part of the app (market green, industry amber, intel violet, war coral, you soft green), `// 01 TITLE` panel headers and `:: LABEL` figure tiles with washes of what they say, module tabs with code and name, a UTC clock and a lit footer, and text on whole pixels in every style.
- **Home is the console of the site**: boot lines, wordmark, a console panel with `try` chips, the module index as compact cards (ordinal, code, name, `native`/`web`, description and wave of the module; `evo-core::wave` is eve's `wave.ts`, 408 cases replayed). A card, a chip or the command button does what it says.
- **The desk's charts**: a gradient depth chart with a joined outline and a grid, candles in green and red with volume tinted by direction, book bars with a gradient and a rule along the foot.
- Tests: 5 for the lit layer (surfaces, steps, edges, domain hues, light themes), 2 for the wave; the eight mutations of the wave and twelve of the lit layer were each seen to fail them.
- `cargo xtask format DIR` and `cargo xtask wave DIR` rebuild their fixtures from eve.

- **The market desk** (`MKT`, `crates/evevoid/src/desk`, ADR 0008): the market page is real. Search by name or open `MKT Tritanium`; the page has the best bid and ask, spread, a depth chart, 90 days of history with volume, ten levels a side, the flip with fees (a maxed trader's: Accounting V, Broker Relations V, neutral standings), a tab per trade hub (Jita, Amarr, Dodixie, Rens, Hek) and the lanes between hubs that still pay after fees and depth. PLEX has its one global market. Numbers print the way eve prints them. Three styles, drawn from eve's mock data in nine new pictures.
- **Game data** (`evo-sde`): CCP's static data as eve.xcy.cx has it (build 3646012), baked into one table the binary carries: 29,085 types, 2,114 market groups, 114 regions, 8,490 systems, 5,210 stations, and eve's type search, checked on 403 queries.
- **ESI client** (`evo-esi`): paged order books and history, cache by `ETag` and `Expires`, back-off on `420` and `429`, a generic `User-Agent`. Blocking `ureq` on `rustls`, on plain threads; nothing asks the network from the drawing thread. `EVEVOID_ESI_BASE` points it at a stand-in server for tests. It first ran against the live ESI on 2026-12-26, once the sandbox was allowed to reach it: the first run found nothing to fix (see `crates/evo-esi/tests/live.rs`, run by hand with `--ignored`).
- `evo-core::format`: eve's number formats with JavaScript's rounding (`toFixed`, `toLocaleString`), 11,713 cases replayed. It found that `serde_json` reads some 17-digit prices one bit off; `float_roundtrip` is on and a test pins it.
- `evo-market::to_book`: eve's pooling of resting orders into price levels, 400 more oracle cases (4,500 in all).
- The bar's module rail now hides when it would run into the command line (below about 1200 px at ten modules); it overlapped it before.
- `evo-esi/tests/live.rs`: four checks of the client against the real ESI (a book read whole, a two-page book, the cache and the `ETag`, an empty history and all five hubs), ignored by default; the gate stays offline.
- `cargo xtask sde` and `cargo xtask esi` rebuild the baked data and the stand-in's fixtures from eve. The proof pictures read every count from the repository.
- Pictures: 56 (nine for the desk); the market module pictures were redrawn.

- **The background** (`evo-theme/src/backdrop.rs`, `evo-ui/src/backdrop.rs`, ADR 0007): eve.xcy.cx's own drifting glyph field, ported (its glyph set, count rule, speeds, accent share and quieter inner pages), drawn as pixel faces in the three styles, as one mesh at ten ticks a second. The panels are glass while it is there, lifted so they keep their separation from the window. On or off from the Look page, `evevoid bg`, the word `BG` or a launcher action; frozen by `animations` off or `reduce_motion`, off in `lite`; free when off. Six pictures are drawn with it off.
- Pictures: `--bg on|off` and `--at SECONDS` for `evevoid --shot`; the golden pictures freeze the field at a fixed time.

- **xcyOS integration** (`evo-hooks`, the XCYOS page, `evevoid hooks`): launcher actions for xcysh, a bar and widget script, notification cards, a tray item with its menu, a dock badge, one instance with hand-over, `evevoid://` and eve.xcy.cx links, the window rule, autostart. See the README's "Inside xcyOS".
- Checked against oxcyde's own code: `tools/oracle-hooks` compiles xcysh's manifest loader and bar-line parser unchanged; all 42 actions load with no problem and 10 bar lines parse to what was meant. The bus is tested against stand-ins with the shell's signatures on a private session bus. Twelve planted bugs were each seen to fail.
- The command line gained `open`, `bar`, `hooks` and `notify`; the app gained the XCYOS page and the words `xcyos`, `hooks` and `integration`.

- `evo-market`: eve's fee model (sales tax and broker fee by skill and standing, the 1 % NPC floor, relist fees), the order book and tick quotes, and the depth walk that finds how many units of an arbitrage still pay. Pure, no dependencies.
- Checked against eve's own `market.ts` and `depth.ts`: 4,100 cases replayed with every float compared bit for bit, including the edges a random book never lands on (a pair worth exactly the epsilon, exactly the margin floor, exactly break-even). Ten planted bugs were each seen to fail it.
- `cargo xtask market ../eve` rebuilds the fixture.

## 0.1.0 (2026-12-26): stage 0

- The window: winit on Wayland, egui on wgpu on Vulkan, whole-pixel drawing, no anti-aliasing.
- The xcyOS look: modern, terminal and pixel, 15 themes, dark and light; follows `~/.config/xcywm/style.json` live, or keeps its own in `~/.config/evevoid/look.json`; checked against xcysh's own code on 174 cases.
- The command line (`Ctrl+K`) and the 39-module registry, checked against eve's own code on 1,688 commands and 135 paths.
- Home screen, Look page, a page for each module that says it is not ported yet.
- The gate (`cargo xtask check`): fmt, clippy, 41 tests, 38 golden pictures, and the scope check (Void, Wayland, Vulkan, xcyOS only).
- `docs/art`: the pictures of the README, drawn from the theme maths.
