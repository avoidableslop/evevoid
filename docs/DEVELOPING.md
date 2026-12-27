# Developing evevoid

How the workspace is laid out, how it is checked, and the commands that build the baked data and the pictures. The app itself is in the [README](../README.md); the design is in [DESIGN.md](DESIGN.md) and the reasons behind the big choices are in [adr](adr).

## The workspace

<p align="center"><img src="art/architecture.svg" alt="The workspace: evo-theme, evo-core, evo-market, evo-sde, evo-esi, evo-industry, evo-intel, evo-war, evo-fit, evo-route, evo-xcy, evo-hooks, evo-ui, evevoid, and what proves each" width="100%"></p>

| crate | what it is |
|---|---|
| `evo-theme` | palettes, theme maths, the three styles, the look model. Pure: no window, no file |
| `evo-core` | the 39 modules and the command grammar, generated from eve's own `modules.ts`, and the number formats of eve's `format.ts` (`1.23M`, `-0.2`, `4h 5m`) with JavaScript's rounding. Pure |
| `evo-market` | eve's market maths: fees and taxes by skill and standing, the order book, the depth walk that finds how many units still pay. Pure, no dependencies; checked bit for bit against eve's own `market.ts`, `depth.ts` and the pooling of `pricing.ts` |
| `evo-sde` | CCP's static data as the web app has it, baked into the tables the binary carries: types, groups, regions, systems, stations, the places of the systems and the stargates between them, and eve's type search. Pure |
| `evo-esi` | the ESI client for the public routes: paged order books, history, prices, industry indices, faction warfare, incursions, the roster calls of intel; `ETag` and `Expires` cache, back-off, a generic `User-Agent`. Blocking `ureq` on `rustls`, called from plain threads |
| `evo-industry` | eve's industry maths: material and time rounding, the job cost, structure and rig bonuses, the quote of a line off the book. Pure; checked bit for bit against eve's own code |
| `evo-intel` | eve's paste parsers (local, d-scan, probe scan) and the counts, with JavaScript's `trim`, `\s` and UTF-16 lengths written out, no regular-expression crate. Pure |
| `evo-war` | eve's faction-warfare board (which systems are on the front line, how far, in what order) and the display of a security, and the seven factions. Pure |
| `evo-fit` | eve's fitting engine: the dogma evaluator with stacking penalties, the ship's figures, the damage of eight kinds of weapon, the reactive armor hardener, the capacitor simulation and the EFT reader, over eve's dogma data baked in. Checked against eve's own code on 1,284 whole fits and 579 pastes |
| `evo-route` | eve's route planner: the gate path by fewest jumps or by security (a ring queue, the way eve breaks a tie), and the capital's jump chain with its fuel, fatigue and cooldown, with V8's `Math.hypot` repeated to the last bit. Pure; checked against eve's own code on 15,082 gate routes, 3,241 jump chains and 4,600 distances |
| `evo-xcy` | where oxcyde's and evevoid's look files are, reading, atomic writing, the inotify watcher |
| `evo-hooks` | the hooks: manifest, bar line, links, one instance, xcywm's IPC, the files, and the session bus (notifications, tray, menu, badge). The shell's own loader and parser check what it writes |
| `evo-ui` | the whole-pixel canvas and every widget, in all three styles, plus the Look page |
| `evevoid` | the window, the command line, the home screen, the XCYOS page and the module pages |
| `xtask` | the gate and the generators |

## How it is checked

Parity is proved by replaying other programs' answers, not by asserting it:

- `theme-oracle.json` is what xcysh's own theme code computes (`tools/oracle` compiles `xcywm-px`'s own `theme.rs` and `style.rs`, unchanged);
- `modules-oracle.json`, `market-oracle.json`, `format-oracle.json`, `sde-oracle.json`, `fit-oracle.json` (1,284 whole ship fits) and `route-oracle.json` (15,082 gate routes, 3,241 jump chains) are what eve's own code answers, run under Node;
- `shell-oracle.json` is what xcysh's own manifest loader and bar-line parser make of evevoid's files (`tools/oracle-hooks`); a test requires every action to load and every bar line to parse to exactly what evevoid meant;
- the 124 pictures in `crates/evevoid/tests/snapshots` are the app itself, drawn by Vulkan and compared pixel for pixel. The gate prefers the software Vulkan device (`mesa-vulkan-lavapipe`) for them so they are the same on every machine. The README shows these same files.

<p align="center"><img src="art/proof.svg" alt="174 theme cases, 1,688 commands, 135 paths, 4,500 market cases, 3,623 industry cases, 11,713 number formats, 403 type searches, 29,085 game types, 4,957 blueprints, 240 whole jobs, 99 rigs, 8,490 systems, 5,210 stations, 6,754 intel pastes, 19,060 pilots and scan rows, 134 war boards, 935 front-line rows, 7,285 securities, 1,184 constellations, 1,284 whole fits, 579 EFT pastes, 249 fit names, 1,334 module slots, 15,082 gate routes, 3,241 jump chains, 4,600 distances, 13,978 stargates, 38 ESI tests, 42 shell actions, 10 bar lines, 124 pictures, 0 other backends" width="100%"></p>

**There is no hosted CI.** The gate is the local one, and it must pass before anything goes to `main`:

```sh
cargo xtask check      # the gate: fmt, clippy -D warnings, every test with the golden pictures, the scope check
cargo xtask scope      # only the scope check
```

The scope check fails if the dependency tree, the sources or the binary say anything but Void, Wayland, Vulkan and xcyOS.

## Generators

Each fixture and each baked table is rebuilt from the program that is its source of truth. The ones that take `../eve` run eve's own code under Node 22 against a checkout of the web app.

```sh
cargo xtask pictures         # draw the golden pictures again (look at them before you commit them)
cargo xtask oracle           # rebuild the theme fixture from tools/oracle (xcywm-px's own code, compiled and run)
cargo xtask modules ../eve   # rebuild the module table and its fixture from a checkout of eve
cargo xtask market ../eve    # rebuild the market fixture: eve's own market.ts and depth.ts
cargo xtask sde ../eve       # rebuild the baked game data, the map and their fixture from eve's own files
cargo xtask industry ../eve  # rebuild the blueprints, the rigs and the industry fixtures from eve's own code
cargo xtask intel ../eve     # rebuild the paste fixture: eve's own parsers
cargo xtask war ../eve       # rebuild the war room fixture: eve's own faction-warfare board and security display
cargo xtask fit ../eve       # rebuild the fitting fixture: eve's own engine on over a thousand fits and pastes
cargo xtask route ../eve     # rebuild the route fixture: eve's own gate paths and jump chains on the real map and on made-up ones
cargo xtask esi ../eve       # rebuild the ESI stand-in's books and histories from eve's mock ESI
cargo xtask hooks            # rebuild the shell fixture: xcysh's own manifest loader and bar parser, compiled and run
cargo xtask vendor           # rebuild vendor/ from the registry (see vendor/README.md)
cargo xtask art              # redraw docs/art from the real theme maths and the fixtures' counts
```

The files in `docs/art` are made by `cargo xtask art`; they are never edited by hand.

## Packaging

`packaging/` holds the desktop entry, the icon, the launcher (`evevoid-launch`, which starts the best installed build the CPU runs) and the `xbps-src` template, which also installs the launcher manifest where xcysh looks for it.
