<p align="center">
  <img src="docs/art/banner.svg" alt="evevoid: EVE Online, native. Void Linux, Wayland, Vulkan, Zen 4 and Zen 5, xcyOS." width="100%">
</p>

**evevoid** is [eve.xcy.cx](https://eve.xcy.cx) as a native app: the market, industry, intel, war room, fitting and route desks of EVE Online, in one Rust binary that draws itself on the GPU in xcyOS's own look. It runs on Void Linux and xcyOS, on Wayland, through Vulkan, and nowhere else. There is no other build, and nothing is kept around for one.

<p align="center"><img src="docs/art/divider.svg" alt="" width="100%"></p>

## What it does

Six desks of eve.xcy.cx, the command line and the home console, and the xcyOS integration, in one binary. A module with no native page opens a page that says so and links to its web version; nothing is pretended.

| desk | what you do there |
|---|---|
| **MKT** market | search any item, read the depth chart, 90 days of history and ten levels a side, work out the flip with fees, switch between trade hubs and read the lanes between them. Numbers print the way eve prints them |
| **IND** industry | pick a product and set the job (runs, the blueprint's ME and TE, structure and rig, where it stands, the system, bids or asks) and read the bill of materials priced at Jita 4-4 off the real book, the install cost from ESI's adjusted prices and the system's cost index, the profit and ISK an hour. All 4,957 blueprints and reactions and 99 rigs are in the binary |
| **INTEL** | paste a local list, a d-scan or a probe scan and read it. A local is resolved through ESI into a table sortable by every column, with the top alliance and corporation as tiles; a d-scan is counted by kind and ranked by distance, a probe scan by signature. The paste is read on this machine; only the pilot names of a local go to ESI |
| **FW** and **INC** war room | faction warfare live from ESI: a tile for each militia, the front line (the twenty systems furthest along toward flipping, with a gauge, who owns and who holds each, and its state) and the militias' week of kills and victory points; and the incursions on the board with their constellation, staging system, phase, boss and influence. Every table sorts by every column |
| **FIT** fits | paste a fit in EFT form (the game's own copy of a fitting, or any tool's export) and read what the ship can do: damage per second and each weapon's volley, reach and sustained rate, the three layers of defence with their resists and what repairs them, effective hit points, CPU, powergrid, calibration, drone bandwidth, slots and hardpoints against what the hull has (red when a fit is over), the capacitor over two hours, speed, align and warp, targeting. Skills are all at level V and damage is against an even profile. Nothing is sent anywhere and nothing is stored |
| **ROUTE** routes | name where from and where to and plan the way on the real map: the gate path of fewest jumps, or the one that keeps out of low and null security (a low-security system counts as six jumps, a null-security one as twelve), with up to three stops on the way; or a capital's chain of cyno jumps for the hull and skills you set, with the isotopes, the fatigue and the cooldown of each jump. A tile says what the other way would have cost, and a strip shows the security of every stop at a glance. `ROUTE jita amarr` plans at once. The map is in the binary: nothing is asked of the network |

The game data (29,085 types, 2,114 market groups, 114 regions, 8,490 systems, 13,978 stargates, 5,210 stations, 1,184 constellations of CCP's own export) is baked into the binary together with eve's type search. Everything live comes from ESI's public routes through a client that keeps an `ETag` and `Expires` cache, backs off on `420` and `429`, and sends a generic `User-Agent`. There is no sign-in.

**Not here:** anything that needs a sign-in (orders, wallet, characters, your own blueprints and skills); for industry the make-or-buy tree, invention, research, copying and a hangar to net against; for intel the zKillboard danger check, the dotlan feed, character lookup and portraits; for the war room a year of history, the insurgency and sovereignty; for fits editing a fit module by module, swapping modules, the damage profile and skill levels as settings, projected effects, fleet boosts, heat, comparing fits and prices; for routes the kill heat of each system on the way, a link to a map site and saved pairs; the rest of the web app's 39 modules.

**Not verified:** speed on a Zen 4 or Zen 5 core · behaviour on real GPUs (everything was drawn by a software Vulkan device) · a live xcywm and xcysh session (the hooks are tested against stand-ins written to the shell's own signatures, and the shell's own loader and parser are compiled and run on what evevoid writes) · a real EVE sign-in · the war room over days · a roster of real pilots in the real window (the intel pictures use invented pilots) · a fit somebody really flies (the engine equals eve's on 1,284 fits, but the pictures use three made-up ones) · a route somebody flies (the planner equals eve's on 15,082 gate routes and 3,241 jump chains; the pictures use the real map and no pilot, fleet or kill) · the live ESI over long runs (the routes have been read for real and matched independent reads, but never for long, and `420` and `429` were never provoked). The gate does not need the network, so the pictures are drawn from test data: the prices, wars and fits in them are not the game's.

<p align="center"><img src="docs/art/proof.svg" alt="174 theme cases, 1,688 commands, 135 paths, 4,500 market cases, 3,623 industry cases, 11,713 number formats, 403 type searches, 29,085 game types, 4,957 blueprints, 240 whole jobs, 99 rigs, 8,490 systems, 5,210 stations, 6,754 intel pastes, 19,060 pilots and scan rows, 134 war boards, 935 front-line rows, 7,285 securities, 1,184 constellations, 1,284 whole fits, 579 EFT pastes, 249 fit names, 1,334 module slots, 15,082 gate routes, 3,241 jump chains, 4,600 distances, 13,978 stargates, 38 ESI tests, 42 shell actions, 10 bar lines, 124 pictures, 0 other backends" width="100%"></p>

## The look

evevoid does not imitate xcyOS: it draws with the same maths. The theme code of oxcyde's `xcywm-px` was ported line for line, and a test compiles the original and checks all 174 cases against the port, every theme, in every style, dark and light.

<p align="center"><img src="docs/art/styles.svg" alt="The same panel in the modern, terminal and pixel styles" width="100%"></p>

<p align="center"><img src="docs/art/themes.svg" alt="Fifteen themes, dark and light" width="100%"></p>

### Lit, like the site

eve.xcy.cx is a true black floor with hairline panels, a mono face, tiny spaced capitals, and a colour for each part of the site. evevoid draws the same way on top of any dark theme: the surfaces are pulled towards black so a panel is told from the floor by its edge and its tint, the market is green, industry amber, intel violet, war coral, panel headers read `// 01 TITLE` and figure tiles `:: LABEL` with a wash of what they say (a bid green, an ask red), and the module cards carry the same ascii wave as the site, computed from the module's code by a port of eve's own `wave.ts`. Home and ops keep the accent of the theme. Light themes are left as they are. ADR 0009 has the measurements.

### The background

Behind the panels there is eve.xcy.cx's own field of drifting glyphs, drawn as small pixel faces in whichever style is on: `. · ' : ; + * x < > ◆`, a few in the accent, wrapping at the edges. The panels are glass while it is there, so it shows through them and around them without making a panel any duller than it is solid. It is quieter on every page but the home screen, as on the site.

It is yours to switch: the **Animated background** toggle on the Look page, `evevoid bg on|off|toggle`, `BG` in the command line, or the launcher action. Off costs nothing at all (no scene, no repaint, solid panels). `animations` off or `reduce_motion` in oxcyde freezes it to one frame; `lite` turns it off. It moves at ten ticks a second and stops asking for frames when the window is not in focus.

Everything is drawn on whole physical pixels with no anti-aliasing, so a hairline stays a hairline at any scale and a pixel-style corner stays a notch. Pixel uses Tiny5 on its own grid, terminal uses Geist Mono, modern uses Geist with Doto for the big figures.

### Where the look comes from

<p align="center"><img src="docs/art/look-contract.svg" alt="style.json feeds the follow-oxcyde switch; the result is one of three styles and fifteen themes" width="100%"></p>

With **follow oxcyde** on (the default when xcyOS is there), evevoid reads `~/.config/xcywm/style.json` (and `style.evevoid.json` for what differs here) and changes the moment the file does, through inotify: no polling, no idle cost. Evevoid never writes into `~/.config/xcywm`. Turn it off on the **Look** page and the choice is evevoid's own, kept in `~/.config/evevoid/look.json`: style, theme, dark or light, your own accent, tint and lift, high contrast, the readability guard, animations.

## Inside xcyOS

evevoid plugs into oxcyde through the hooks oxcyde itself documents and reads, with no private protocol. Every file it writes is one you can read, and `evevoid hooks remove` takes back exactly what `evevoid hooks install` wrote and nothing else.

| hook | what it does | where |
|---|---|---|
| **launcher** | 42 actions for xcysh's launcher: every module, the look page, this page | `~/.config/xcywm/integrations/evevoid.json` (a package puts it in `/usr/share/xcywm/integrations`) |
| **bar and widget** | EVE time in the bar and a countdown in the hour before the 11:00 UTC downtime; also a source for the `script` widget | `~/.config/xcywm/scripts/evevoid` → module `x:evevoid` |
| **notifications** | cards with urgency, buttons and a progress bar through `org.freedesktop.Notifications`; a click comes back and opens the window. Optional downtime alerts: a card ten minutes before, a countdown bar on the dock icon in the last hour | session bus |
| **tray** | a status item with the pixel mark, a tooltip and a menu (show, market, look, xcyOS, the site, quit) | `org.kde.StatusNotifierItem`, `com.canonical.dbusmenu` |
| **dock badge** | a count and a progress bar on the icon | `com.canonical.Unity.LauncherEntry` |
| **app id and entry** | the Wayland `app_id` is `cx.xcy.evevoid`, the desktop entry has the same `StartupWMClass`, so window rules, the dock and session restore all mean this app | `~/.local/share/applications/cx.xcy.evevoid.desktop` |
| **window rule** | printed, never installed: `~/.config/xcywm/config.toml` is yours, and a file there replaces the system one. `evevoid hooks print window-rule` | your `config.toml` |
| **one instance** | a second start hands its request to the open window and leaves (3 ms); the window is raised through xcywm's IPC | `$XDG_RUNTIME_DIR/evevoid/` |
| **links** | `evevoid://open/MKT%20TRITANIUM`, or a page of eve.xcy.cx such as `https://eve.xcy.cx/market?q=Tritanium`, opens its twin here | the desktop entry claims `x-scheme-handler/evevoid` |
| **autostart** | an XDG autostart entry, only when you switch it on | `~/.config/autostart/` |

```sh
evevoid hooks install [--autostart]   # write the launcher manifest, the bar script and the desktop entry
evevoid hooks doctor                  # which of them are live, and why not
evevoid open MKT TRITANIUM            # or a link; hands over to the open window
evevoid bar                           # one line for the bar
evevoid notify "Hauler docked" --urgency low
```

The **XCYOS** page of the app shows the same checks live, with buttons to install, send a test card, test the badge and copy the window rule. Under it, the proof is not a claim: `tools/oracle-hooks` compiles xcysh's own manifest loader and bar-line parser, unchanged, and `cargo xtask hooks` stores what they make of evevoid's files; a test requires every action to load and every bar line to parse to exactly what evevoid meant.

## What it runs on

<p align="center"><img src="docs/art/scope.svg" alt="Void Linux, xcyOS, Wayland, winit, egui, wgpu, Vulkan, the GPU" width="100%"></p>

The scope is a property of the build, not a sentence in a document. `cargo xtask scope` fails the gate if the dependency tree, the sources or the binary say otherwise: the event loop is Wayland's whatever the environment names, the GPU backend is Vulkan's whatever `WGPU_BACKEND` says, the program refuses to start where no Wayland compositor is named, and the binary links nothing but libc at load time.

## Build and run

On Void or xcyOS, with Rust 1.92 or newer:

```sh
xbps-install -S rust cargo vulkan-loader wayland libxkbcommon   # plus your GPU's Vulkan driver, e.g. mesa-vulkan-radeon or nvidia
cargo build --release
./target/release/evevoid
```

| | |
|---|---|
| `Ctrl+K` | the command line: `MKT TRITANIUM`, `MAP JITA`, `IND`, `LOOK`; ↑ ↓ and `Tab` pick a suggestion, `Enter` goes, `Esc` leaves |
| `evevoid --shot out.png --view look --style pixel --theme neon --light` | draw one frame of one look to a PNG and exit, without touching your files |
| `XCYWM_STYLE=/path/to/style.json evevoid` | follow another style file for one run |

## Zen builds

<p align="center"><img src="docs/art/zen.svg" alt="One source, three builds: x86-64-v3, znver4, znver5, a launcher, and an empty bench" width="100%"></p>

The package holds the plain x86-64 build, which runs on every PC. The same source also builds three tuned ways, and `packaging/evevoid-launch` starts the best installed build that the CPU runs:

```sh
RUSTFLAGS="-C target-cpu=znver4"  cargo build --release     # Zen 4
RUSTFLAGS="-C target-cpu=znver5"  cargo build --release     # Zen 5
RUSTFLAGS="-C target-cpu=x86-64-v3" cargo build --release   # the control
```

Both Zen builds compile and run: on an AVX-512 Intel machine each one drew a picture byte for byte equal to the control's. **No speed-up is claimed**, because none was measured: that needs real Zen hardware. A UI that draws a few thousand rectangles is bound by the GPU, not by the instruction set; the flavours are there for the number-crunching (the depth walk, the fitting engine), and each one goes into the package only once it beats the plain build on the machine that matters.

## Working on it

<p align="center"><img src="docs/art/architecture.svg" alt="The workspace: evo-theme, evo-core, evo-market, evo-sde, evo-esi, evo-industry, evo-intel, evo-war, evo-fit, evo-route, evo-xcy, evo-hooks, evo-ui, evevoid, and what proves each" width="100%"></p>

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
| `evo-hooks` | the hooks above: manifest, bar line, links, one instance, xcywm's IPC, the files, and the session bus (notifications, tray, menu, badge). The shell's own loader and parser check what it writes |
| `evo-ui` | the whole-pixel canvas and every widget, in all three styles, plus the Look page |
| `evevoid` | the window, the command line, the home screen, the XCYOS page and the module pages |
| `xtask` | the gate and the generators |

```sh
cargo xtask check      # the gate: fmt, clippy -D warnings, every test with the golden pictures, the scope check
cargo xtask scope      # only the scope check
cargo xtask pictures   # draw the golden pictures again (look at them before you commit them)
cargo xtask oracle     # rebuild the theme fixture from tools/oracle (xcywm-px's own code, compiled and run)
cargo xtask modules ../eve   # rebuild the module table and its fixture from a checkout of eve
cargo xtask market ../eve    # rebuild the market fixture: eve's own market.ts and depth.ts, executed under node
cargo xtask sde ../eve       # rebuild the baked game data and its fixture from eve's own files
cargo xtask industry ../eve  # rebuild the blueprints, the rigs and the industry fixtures from eve's own code
cargo xtask intel ../eve     # rebuild the paste fixture: eve's own parsers, executed under node
cargo xtask war ../eve       # rebuild the war room fixture: eve's own faction-warfare board and security display
cargo xtask fit ../eve       # rebuild the fitting fixture: eve's own engine on over a thousand fits and pastes
cargo xtask route ../eve     # rebuild the route fixture: eve's own gate paths and jump chains on the real map and on made-up ones
cargo xtask esi ../eve       # rebuild the ESI stand-in's books and histories from eve's mock ESI
cargo xtask hooks      # rebuild the shell fixture: xcysh's own manifest loader and bar parser, compiled and run
cargo xtask vendor     # rebuild vendor/ from the registry (see vendor/README.md)
cargo xtask art        # redraw docs/art from the real theme maths
```

**There is no hosted CI.** The gate is the local one, and it must pass before anything goes to `main`. Parity is proved by replaying other programs' answers, not by asserting it: `tests/fixtures/theme-oracle.json` is what xcysh's own code computes, `modules-oracle.json`, `market-oracle.json`, `format-oracle.json`, `sde-oracle.json`, `fit-oracle.json` (1,284 whole ship fits) and `route-oracle.json` (15,082 gate routes, 3,241 jump chains) are what eve's own code answers, `shell-oracle.json` is what xcysh's own loader and parser make of evevoid's files, and the 124 pictures in `crates/evevoid/tests/snapshots` are the app itself, drawn by Vulkan and compared pixel for pixel. The gate prefers the software Vulkan device (`mesa-vulkan-lavapipe`) for them so they are the same on every machine.

The design is in [docs/DESIGN.md](docs/DESIGN.md); the reasons behind the big choices are in [docs/adr](docs/adr).

## Packaging

`packaging/` holds the desktop entry, the icon, the launcher and the `xbps-src` template, which also installs the launcher manifest where xcysh looks for it. On xcyOS: `oxcy pkg group add evevoid`.

## Licence

MIT, see [LICENSE](LICENSE). The ported theme code, the fonts, the vendored crates and the marks of EVE Online and xcyOS are covered in [NOTICE.md](NOTICE.md).

<p align="center"><img src="docs/art/logo.svg" alt="" width="64"></p>
