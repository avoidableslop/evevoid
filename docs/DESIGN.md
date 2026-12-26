# evevoid: design

## Intent

[eve.xcy.cx](https://eve.xcy.cx) is a web app with 39 modules: market, industry, intel, war room, fits, routes, characters. evevoid is the same tool as one native Rust program for **Void Linux and xcyOS, on Wayland, through Vulkan**, drawn in xcyOS's own look, tuned for Zen 4 and Zen 5. It is a separate repository and an xcyOS app, not part of the web app.

## Decisions

| decision | what it means |
|---|---|
| a native app: full Rust, Void, Wayland, GPU, Zen 4/5, xcyOS look | one binary that draws itself through Vulkan, in xcyOS's own look, with the same theme maths |
| all three styles, all fifteen themes, selectable like in xcysh | the Look page and `style.json` choose among the 3 styles × 15 themes × dark and light |
| the stack is egui | egui on wgpu, winit for Wayland (ADR 0002) |
| the scope | Void Linux, Wayland, Vulkan and xcyOS, and nothing else: no other OS, display server, distribution or init system, in the build or in the sources (ADR 0001) |
| no PRs, no hosted CI | the local gate, straight to `main` |

## Goals

- Look exactly like xcyOS's own programs: the same theme maths, the three styles, the fifteen themes, dark and light, following `style.json` live.
- Be provably the same program as eve where it computes: parity by replaying eve's own answers, not by reading its code twice.
- Cost nothing at rest: no polling, no timers when nothing changes, no async runtime.
- Draw crisp: whole physical pixels, no anti-aliasing, any scale.
- Keep the scope a property of the build.

## Non-goals

- Any build other than Void and xcyOS on Wayland and Vulkan, and any code kept in case one is wanted.
- A plug-in system, a settings screen beyond the Look page, themes beyond the fifteen.
- Translating the interface (it is English only; see the open questions).

## How it is built

```
xcywm-px theme.rs, style.rs ──compiled unchanged──▶ evo-theme ─┬─▶ evo-ui ──┐
eve modules.ts ────────────────executed───────────▶ evo-core ──┼────────────┼─▶ evevoid ─▶ xcywm
~/.config/xcywm/style.json ──inotify, read only───▶ evo-xcy ───┘────────────┘
```

- **evo-theme** is pure: `Palette`, `Theme::new(pal, tint, glass, lift, inner, light)` with the readability guard, `dressed(kind)`, `high_contrast`, the three `Style`s, and `Look::build(&Settings)`. The window is opaque, so `glass` is forced to 1.
- **evo-xcy** finds the files (`XDG_CONFIG_HOME`, `XCYWM_STYLE`), merges `style.json` (else `shell.json`) with `style.evevoid.json` the way oxcyde does (a key is replaced whole, only `colors` merge), writes evevoid's own look atomically without following links, and wakes the UI from an inotify thread.
- **evo-ui** turns the primitives of `xcywm-px` (`notched`, hard and soft shadows, `pxbox`, brackets, gauges, separators) into egui shapes snapped to physical pixels, and builds every widget on them in all three styles. Tiny5 is drawn on its own grid; other faces are sized to Tiny5's cap height.
- **evo-market** is the first piece of eve's logic that is not a table: `fees_for`, `net_of`, `sale_proceeds`, `price_tick`, `outbid_price`, `book_best`, `tick_quote`, `walk_arb`, `trim_for_arb`. It has no dependencies. JavaScript's `Math.round` (ties toward +infinity) and `toFixed(2)` are written out in `js.rs`, because that is what eve's numbers are made of.
- **evo-hooks** is every contact with the desktop that is not drawing: the launcher manifest and bar script evevoid writes for xcysh, notification cards, a StatusNotifierItem with a dbusmenu, the Unity launcher-entry badge, a one-instance socket, xcywm's IPC (`Focus`, `State`), `evevoid://` and eve.xcy.cx links, the desktop entry, autostart entry and window-rule text. It is plain std plus the blocking zbus client, the same one the shell is written with. See ADR 0006.
- **evo-fit** is eve's fitting engine (`src/lib/fit`): the dogma evaluator (modifier edges resolved per item, operations in pyfa's order, stacking penalties by group), the ship's statistics (defence, resources, capacitor, speed, targeting and the damage of turrets, launchers, smartbombs, drones, fighters, bombs, breachers, doomsday weapons and vorton projectors), the reactive armor hardener's adaptation, the capacitor simulation and the EFT reader, over eve's own dogma data baked into the crate. It depends on `serde` and `evo-intel` (for JavaScript's `trim` and line rules) and nothing else; no regular-expression crate.
- **evo-core** holds the generated module table and the command grammar (`resolve_command`, `search_modules`, `module_at`).
- **evevoid** is the window, the home screen, the Look page, the command line and the module pages.

## The look contract

Apps of oxcyde read `~/.config/xcywm/style.json`: `preset` (modern, terminal, pixel), `palette` (one of fifteen ids), `accent`, `light`, `tint`, `lift`, `inner`, `colors`, `highContrast`, `readabilityGuard`, `corners`, `shadow`, `bevel`, `cells`, `smooth`, `animations`, `reduceMotion`, and more. evevoid honours the ones it draws with. **Follow oxcyde** (default) reads them live; switching it off on the Look page starts from what was being followed and keeps the person's own in `~/.config/evevoid/look.json`. evevoid never writes into `~/.config/xcywm`.

On top of the contract there is the **lit layer** (ADR 0009): on a dark theme the surfaces are pulled towards black, and each part of the app (market, industry, intel, war) draws with its own accent through the ordinary accent setting, the way eve.xcy.cx's pages do. The colours the theme gives meaning (text, ok, warn, err) are never changed, and light themes are left alone.

## How it is checked

| what | how |
|---|---|
| theme maths, 174 cases | `tools/oracle` compiles xcywm-px's own `theme.rs` and `style.rs` (kept unchanged in `tools/oracle/orig`) and dumps every theme × side × style, sliders, own accents, high contrast; `evo-theme/tests/oracle.rs` replays them |
| command grammar, 1,688 commands + 135 paths | `tools/gen-modules.mjs` runs eve's `modules.ts` under Node and dumps what it answers; `evo-core/tests/parity.rs` replays them. A planted bug was seen to fail it |
| market maths, 4,500 cases | `tools/gen-market.mjs` runs eve's `market.ts` and `depth.ts` (Node strips the types) on seeded random fee profiles, books, quotes and walks, plus the edges a random book never lands on, and dumps every answer; `evo-market/tests/parity.rs` replays them and compares every float bit for bit. Ten planted bugs were each seen to fail it (a rounding mode, a tie break, a boundary `<` against `<=`, the broker-fee floor and the structure-fee clamp); seven more on the pooling of `pricing.ts` (one was an unstable sort, which a short book hides) |
| number formats, 11,713 cases | `tools/gen-format.mjs` runs eve's `format.ts` under Node on edge values and seeded random ones; `evo-core/tests/format.rs` replays them. `serde_json` needs `float_roundtrip` (it reads a 17-digit price one bit off otherwise, which prints `.15` where eve prints `.14`), and a test pins it. Planted bugs each fail it, except one that changes nothing at exactly 100 |
| game data and search, 29,085 types + 403 searches | `tools/gen-sde.mjs` reads eve's baked files and `type-search.ts`; `evo-sde/tests` require the same counts, the same record for sampled ids and the same ranked ids for 403 queries |
| the ESI client | `evo-esi/tests/client.rs` runs it against a loopback server written for the test: paging (a short page is the last, 404 past page one is the end, ten pages at most, duplicates by order id), cache bounds, `ETag`, back-off on `420` and `429`, a history that 404s meaning nobody traded it. More than a dozen planted bugs were each seen to fail (a dedupe, a boundary of the page count, a back-off kept too short, a 404 read as a failure). Run against the live ESI by hand on 2026-12-26 (`tests/live.rs`, ignored by default): a book matched an independent read exactly, a two-page book was walked, a revalidation got `304`. Not run for long; `420` and `429` never provoked live |
| industry maths, 3,623 cases + 240 whole jobs | `tools/gen-industry.mjs` runs eve's `industry/*.ts` (material and time rounding, the job cost with its SCC surcharge and facility tax, structure and rig bonuses, whether a rig reaches a product, the quote of each line off the book) and dumps every answer; `evo-industry/tests/parity.rs` replays them with floats compared bit for bit, 240 of them whole jobs end to end. The generator covers research, invention, copying, clamps, a role guard and zero runs. Planted bugs each fail it, but for one `min` that changes nothing |
| blueprints and rigs, 4,957 + 99 | `tools/gen-industry.mjs` bakes eve's `blueprints.json` and `rigs.json` into one table; `evo-sde/tests/industry.rs` requires the same counts and the same records for sampled ids |
| intel parsers, 6,754 pastes + 19,060 rows | `tools/gen-intel.mjs` runs eve's `intel.ts` (the sniffer, the local, d-scan and probe-scan parsers, the counts) on pastes made of awkward text on purpose: chat lines with clocks and speech, brackets that never close, names of 2, 3, 64 and 65 UTF-16 units, tabs and runs of spaces, codes of every wrong length, random strings out of an alphabet of all of those; `evo-intel/tests/parity.rs` replays them. Planted bugs in the parsers each fail it |
| war room board, 134 boards + 2,958 rows + 935 front-line rows | `tools/gen-war.mjs` runs eve's `services/fw.ts` `fwBoard` with its two imports stubbed (`tools/war-hooks.mjs`) on boards built to lie on its edges: a threshold of zero or none, points missing or negative, a percent on exactly a half, divide-before-scale pairs like `23/40` and `29/200`, a count that overshoots, w-space and unknown systems, absent or null owners, sorts full of ties. `evo-war/tests/parity.rs` replays them through the same ESI parsers the window uses. The same generator runs eve's `format.ts` (`secDisp`, `secStr`, `secBand`, `secColor`) on 2,000+ values, and dumps eve's seven factions. Planted bugs each fail it, including in the order of operations of the percent |
| fitting engine, 1,284 whole fits + 579 pastes + 249 names + 400 charge lists + 1,334 slots | `tools/gen-fit.mjs` runs eve's `analyse`, `parseFit`, `chargesFor`, `slotOf` and name lookup under Node on fits written out of real modules, on at least two fits for every active or targeted effect the data has, on the rare modules (bombs, breachers, doomsday weapons, vorton projectors, cynosural and jump drives, bastion and triage), on every fighter, and on a seeded generator over every hull; a tenth of them run under an uneven damage profile. `evo-fit/tests/parity.rs` builds the same JSON from its own answer and deep-compares it (numbers to 1e-9 relative, shape exactly). The pastes are damaged the ways pastes are (byte-order mark, CRLF, counts with commas, `/OFFLINE`, empty-slot lines, unknown names, charges that do not fit, no header, a spare module). Operator mutants of the port were run in three samples; each miss became a case or is listed in ADR 0013 as equal on this data. |
| route planner, 15,082 gate routes + 3,241 jump chains + 4,600 distances + 6,051 names | `tools/gen-route.mjs` runs eve's `route-graph.ts`, `jump.ts` and `format.ts` under Node: 4,842 routes between real systems in both modes (1,151 where the safe way differs from the shortest), 10,240 more on 320 small made-up maps built to tie, 587 jump chains between real systems and 2,654 on 194 small spaces (lines of up to 80 systems run a chain into its sixty-jump limit, twins of a system sit at the end of the range, regions lie on each side of the ones that bar a chain), 4,000 distances between real pairs and 600 odd ones, 26 security bands, the five hull classes, 6,051 typed names. `evo-route/tests/parity.rs` replays them, every figure to the last bit, including V8's `Math.hypot` (`js::hypot3`). Of two equal routes the one through the gate listed last wins, a chain of 60 jumps is allowed and one of 61 is refused, and a leg into a system the table does not list is dropped with its numbers kept: each is a case the replay pins. Operator mutants of the port are listed in ADR 0014. |
| the route desk | `route/model.rs` has the names, the query, the tiles, the rows and the examples as plain functions with unit tests. `tests/route.rs` draws a gate route in three styles, the safe way round, a way with stops, a chain in three styles, the empty page in three styles and the three ways a plan fails, and clicks the buttons, the chips and the command |
| the fits desk | `fit/model.rs` has the figures, the tiles, the bars, the order of every column and the examples as plain functions with unit tests. `tests/fit.rs` draws the page in three styles, an over-full fit, a fit with fighters, a narrow window, the empty page and a paste that is not a fit, and clicks the buttons and the columns |
| the war room desk | `war/model.rs` has the names, the orders of every column, the tiles and the status line as plain functions with unit tests; about forty planted bugs were each seen to fail them (one is equivalent). `tests/war.rs` draws both pages in three styles and the states that matter (ESI down, one route missing, nothing under attack, no militias, a bare board, one incursion) and clicks the columns. Run once against the live ESI (`tests/war_live.rs`, ignored): the boards held together and equalled an independent read |
| the intel desk | `intel/model.rs` has the roster pipeline (names, one affiliation call, sheets six at a time, organisation names), the caps and what the page says about them, and the ordering of every column, as plain functions with unit tests; about fifty planted bugs were each seen to fail them. The page is drawn by `tests/intel.rs` in three styles and the states that matter (resolving, ESI down, partial, over the cap, a d-scan, a probe scan, nothing recognisable), and the box is typed into and the headers clicked. Run once against the live ESI with invented names (`tests/intel_live.rs`, ignored): an empty roster, no error |
| the industry desk | `industry/model.rs` has what the page decides (what the controls are kept to, where a system stands, the Jita book, the cheapest systems, the depth note, the status line) as plain functions with unit tests; planted bugs on them were each seen to fail, and two guards that could never act were removed instead of tested. The page is drawn by `tests/industry.rs` in three styles and the states that matter (a reaction, a structure that cannot do the job, asks, no lists, ESI down, an item nothing builds, an unknown name), and the controls are clicked |
| the market desk | `desk/model.rs` has the numbers (spread, flip, depth window, lanes, history stats) as plain functions with hand-checked unit tests; planted bugs each fail a test. The page is drawn from eve's mock data by `tests/desk.rs`, in three styles and seven states (landing, unknown name, not sold, down, another hub, lanes) |
| xcyOS hooks, 42 actions and 10 bar lines | `tools/oracle-hooks` compiles xcysh's own manifest loader (`integrations.rs`) and bar-line parser (`plugins.rs`) unchanged; `cargo xtask hooks` stores what they make of evevoid's files; `evo-hooks/tests/hooks.rs` requires every action to load and every line to parse as meant, and every icon and colour to be one the shell draws (its loader does not check those). Twelve planted bugs were each seen to fail it |
| the session bus | a private `dbus-daemon` per test, with stand-ins for the shell's notification server and tray watcher written to the shell's own signatures: types of the hints, a click coming back, the menu as the shell reads it, a watcher that appears late, the badge, no bus at all |
| drawing, 124 pictures | `egui_kittest` draws the real app through wgpu on Vulkan: each style, each theme, dark and light, Look page, module page |
| behaviour | tests click a style card and a swatch and type a command |
| scope | `cargo xtask scope`: dependency tree, sources, binary. A planted X11 feature was seen to fail it |
| launcher | five invented CPUs, no Zen core needed |

**What this environment could not check:** speed on Zen 4/5, behaviour on real GPUs (a software device drew everything), VRR and HDR, a live xcywm and xcysh session (the hooks are checked against the shell's code and signatures, not against the running shell), a real EVE sign-in.

## What is built, and what is not

- **Built:** the window, the look, the command line, the module registry, the gate; the market maths, the game data and the ESI client for the public routes; the market, industry, intel, war room (faction warfare and incursions), fits and routes desks; the xcyOS integration.
- **Needs sign-in, not built:** PKCE sign-in through the system browser with the refresh token in the Secret Service; characters, orders, wallet, the ledger, the profit basket, reprocessing, your own blueprints and skills.
- **Desks, what each leaves out:** industry has no make-or-buy tree, invention, research, copying or hangar; intel has no zKillboard danger check, dotlan feed, character lookup or portraits; the war room has no year of history, insurgency or sovereignty; fits has no editing, swapping, projected effects, fleet boosts, heat, comparing or prices; routes has no kill heat for the systems on the way, no link to a map site and no saved pairs.
- **Zen flavours:** measured on real Zen hardware, and shipped only if they win.

## Zen

The package holds one build, plain x86-64, which runs on every PC xcyOS runs on. The same source also builds as `x86-64-v3` (the control), `znver4` and `znver5`; `packaging/evevoid-launch` picks the best one installed by CPU flags (override: `EVEVOID_FLAVOUR`). A flavour ships only if it beats the control in a benchmark on a machine of that kind. For the UI alone the gain is expected to be small, since it is bound by the GPU; the flavours earn their place in the number-crunching (the depth walk, the fitting engine). LTO fat, one codegen unit, `panic = abort`, stripped: the control build is 14.3 MB.

## Open questions

1. **Interface language.** xcysh speaks eight (ru en pt-BR es de fr uk pl). evevoid is English only. Wanted, and which?
2. **Sign-in.** It needs an ESI application registered for a loopback redirect (`http://127.0.0.1:<port>/callback`). Who registers it, under which CCP account?
