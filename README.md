<p align="center">
  <img src="docs/art/banner.svg" alt="evevoid: EVE Online, native. Void Linux, Wayland, Vulkan, Zen 4 and Zen 5, xcyOS." width="100%">
</p>

**evevoid** is [eve.xcy.cx](https://eve.xcy.cx) as a native app: the market, industry, intel, war room, fitting and route desks of EVE Online, in one Rust binary that draws itself on the GPU in xcyOS's own look. It runs on Void Linux and xcyOS, on Wayland, through Vulkan, and nowhere else.

<p align="center"><img src="docs/art/divider.svg" alt="" width="100%"></p>

Every picture below is the app itself, drawn by Vulkan. The systems, items and ships in them are the game's; the prices, pilots, wars and fits are made up.

## The desks

Type a command with `Ctrl+K` (`MKT TRITANIUM`, `IND RIFTER`, `ROUTE JITA AMARR`, `FIT`, `INTEL`, `FW`, `INC`), pick a page on the home screen, or open a link: `evevoid://open/MKT%20TRITANIUM`, or any page of eve.xcy.cx, such as `https://eve.xcy.cx/market?q=Tritanium`, opens its twin here. The commands are the web app's own. A module with no native page opens a page that says so and links to its web version.

### MKT: market

Search any item by name and read it: the depth chart, 90 days of candles and volume, ten levels a side of the order book, the flip with fees (a maxed trader's, at neutral standings), the five hubs side by side (Jita, Amarr, Dodixie, Rens, Hek) and the lanes between them. Numbers print the way eve prints them (`1.23M`, `-0.2`, `4h 5m`).

<p align="center"><img src="crates/evevoid/tests/snapshots/desk-modern.png" alt="The market desk on Tritanium in the modern style: best ask and bid, depth chart, 90 days of history, the order book, station trade and the five hubs" width="100%"></p>

### IND: industry

Pick a product and set the job: runs, the blueprint's ME and TE, structure and rig, where it stands, the system, bids or asks. Read the bill of materials priced at Jita 4-4 off the real book, the install cost from the adjusted prices and the system's cost index, the profit and the ISK an hour. All 4,957 blueprints and reactions and 99 rigs are in the binary.

<p align="center"><img src="crates/evevoid/tests/snapshots/ind-modern.png" alt="The industry desk on a Rifter: job settings, materials, job cost, revenue, profit and ISK an hour, bill of materials and install cost" width="100%"></p>

### INTEL: local, d-scan, probe scan

Paste a local list, a d-scan or a probe scan and read it. A local is resolved through ESI into a table sortable by every column, with the top alliance and corporation as tiles; a d-scan is counted by kind and ranked by distance, a probe scan by signature. The paste is read on this machine; only the pilot names of a local go to ESI.

<p align="center"><img src="crates/evevoid/tests/snapshots/intel-modern.png" alt="The intel desk on a pasted local: pilots, top alliance and corporation, a table of pilots with corporation, alliance and security status" width="100%"></p>

### FW and INC: the war room

Faction warfare live from ESI: a tile for each militia, the front line (the twenty systems furthest along toward flipping, with a gauge, who owns and who holds each, and its state) and the militias' week of kills and victory points. And the incursions on the board with their constellation, staging system, phase, boss and influence. Every table sorts by every column.

<p align="center"><img src="crates/evevoid/tests/snapshots/war-fw-modern.png" alt="The faction warfare page: four militia tiles, the front line of twenty systems with contest gauges, and the militias' week" width="100%"></p>

<p align="center"><img src="crates/evevoid/tests/snapshots/war-inc-modern.png" alt="The incursions page: incursions on the board, systems infested, with their boss, and a table by constellation" width="100%"></p>

### FIT: fittings

Paste a fit in EFT form (the game's own copy of a fitting, or any tool's export) and read what the ship can do: damage per second and each weapon's volley, reach and sustained rate, the three layers of defence with their resists and what repairs them, effective hit points, CPU, powergrid, calibration, drone bandwidth, slots and hardpoints against what the hull has (red when a fit is over), the capacitor over two hours, speed, align and warp, targeting. Skills are all at level V and damage is against an even profile. Nothing is sent anywhere and nothing is stored.

<p align="center"><img src="crates/evevoid/tests/snapshots/fit-rifter-modern.png" alt="The fitting desk on a Rifter: damage, effective hit points, speed and capacitor tiles, weapons, defence layers with resists, resources, capacitor, targeting and navigation" width="100%"></p>

### ROUTE: routes

Name where from and where to and plan the way on the real map: the gate path of fewest jumps, or the one that keeps out of low and null security (a low-security system counts as six jumps, a null-security one as twelve), with up to three stops on the way. Or a capital's chain of cyno jumps for the hull and skills you set, with the isotopes, the fatigue and the cooldown of each jump. A tile says what the other way would have cost, and a strip shows the security of every stop at a glance. `ROUTE jita amarr` plans at once. The map is in the binary: nothing is asked of the network.

<p align="center"><img src="crates/evevoid/tests/snapshots/route-jita-amarr-modern.png" alt="The route desk planning Jita to Amarr: eleven jumps, one low-security system, the security strip and the itinerary" width="100%"></p>

<p align="center"><img src="crates/evevoid/tests/snapshots/route-chain-modern.png" alt="The route desk planning a black ops jump chain from Tama to 1DQ1-A: seven jumps, 50.3 light years, isotopes, fatigue and the cyno chain" width="100%"></p>

The same plan in the other two styles:

<p align="center">
  <img src="crates/evevoid/tests/snapshots/route-jita-amarr-terminal.png" alt="Jita to Amarr in the terminal style" width="49%">
  <img src="crates/evevoid/tests/snapshots/route-jita-amarr-pixel.png" alt="Jita to Amarr in the pixel style" width="49%">
</p>

## The look

evevoid does not imitate xcyOS: it draws with the same maths. The theme code of oxcyde's `xcywm-px` is ported line for line, and a test compiles the original and checks 174 cases against the port, every theme, in every style, dark and light. There are three styles and fifteen themes, dark and light.

<p align="center"><img src="docs/art/styles.svg" alt="The same panel in the modern, terminal and pixel styles" width="100%"></p>

<p align="center"><img src="docs/art/themes.svg" alt="Fifteen themes, dark and light" width="100%"></p>

<p align="center">
  <img src="crates/evevoid/tests/snapshots/look-modern-amber-light.png" alt="The Look page in the modern style, amber theme, light" width="33%">
  <img src="crates/evevoid/tests/snapshots/look-pixel-violet-light.png" alt="The Look page in the pixel style, violet theme, light" width="33%">
  <img src="crates/evevoid/tests/snapshots/look-terminal-sakura-light.png" alt="The Look page in the terminal style, sakura theme, light" width="33%">
</p>

With **follow oxcyde** on (the default when xcyOS is there), evevoid reads `~/.config/xcywm/style.json` (and `style.evevoid.json` for what differs here) and changes the moment the file does, through inotify: no polling, no idle cost. It never writes your xcywm style or config. Turn it off on the **Look** page and the choice is evevoid's own, kept in `~/.config/evevoid/look.json`: style, theme, dark or light, your own accent, tint and lift, high contrast, the readability guard, animations.

<p align="center"><img src="docs/art/look-contract.svg" alt="style.json feeds the follow-oxcyde switch; the result is one of three styles and fifteen themes" width="100%"></p>

### Lit, like the site

eve.xcy.cx is a true black floor with hairline panels, a mono face, tiny spaced capitals, and a colour for each part of the site. evevoid draws the same way on top of any dark theme: the surfaces are pulled towards black so a panel is told from the floor by its edge and its tint, the market is green, industry amber, intel violet, war coral, panel headers read `// 01 TITLE` and figure tiles `:: LABEL` with a wash of what they say (a bid green, an ask red), and the module cards carry the same ascii wave as the site, computed from the module's code. Home and ops keep the accent of the theme. Light themes are left as they are.

Everything is drawn on whole physical pixels with no anti-aliasing, so a hairline stays a hairline at any scale and a pixel-style corner stays a notch. Pixel uses Tiny5 on its own grid, terminal uses Geist Mono, modern uses Geist with Doto for the big figures.

### The background

Behind the panels there is eve.xcy.cx's own field of drifting glyphs, drawn as small pixel faces in whichever style is on: `. · ' : ; + * x < > ◆`, a few in the accent, wrapping at the edges. The panels are glass while it is there, so it shows through them and around them. It is quieter on every page but the home screen, as on the site.

<p align="center">
  <img src="crates/evevoid/tests/snapshots/home-modern-noir-dark.png" alt="The home screen with the animated background on" width="49%">
  <img src="crates/evevoid/tests/snapshots/home-modern-noir-dark-nobg.png" alt="The home screen with the animated background off" width="49%">
</p>

It is yours to switch: the **Animated background** toggle on the Look page, `evevoid bg on|off|toggle`, `BG` in the command line, or the launcher action. Off costs nothing at all (no scene, no repaint, solid panels). `animations` off or `reduce_motion` in oxcyde freezes it to one frame; `lite` turns it off. It moves at ten ticks a second and stops asking for frames when the window is not in focus.

## Inside xcyOS

evevoid plugs into oxcyde through the hooks oxcyde itself documents and reads, with no private protocol. Every file it writes is one you can read, and `evevoid hooks remove` takes back exactly what `evevoid hooks install` wrote and nothing else.

| hook | what it does | where |
|---|---|---|
| **launcher** | 42 actions for xcysh's launcher: every module, the look page, this page | `~/.config/xcywm/integrations/evevoid.json` (the package puts it in `/usr/share/xcywm/integrations`) |
| **bar and widget** | EVE time in the bar and a countdown in the hour before the 11:00 UTC downtime; also a source for the `script` widget | `~/.config/xcywm/scripts/evevoid` → module `x:evevoid` |
| **notifications** | cards with urgency, buttons and a progress bar through `org.freedesktop.Notifications`; a click comes back and opens the window. Optional downtime alerts: a card ten minutes before, a countdown bar on the dock icon in the last hour | session bus |
| **tray** | a status item with the pixel mark, a tooltip and a menu (show, market, look, xcyOS, the site, quit) | `org.kde.StatusNotifierItem`, `com.canonical.dbusmenu` |
| **dock badge** | a count and a progress bar on the icon | `com.canonical.Unity.LauncherEntry` |
| **app id and entry** | the Wayland `app_id` is `cx.xcy.evevoid`, the desktop entry has the same `StartupWMClass`, so window rules, the dock and session restore all mean this app | `~/.local/share/applications/cx.xcy.evevoid.desktop` |
| **window rule** | printed, never installed: `~/.config/xcywm/config.toml` is yours, and a file there replaces the system one. `evevoid hooks print window-rule` | your `config.toml` |
| **one instance** | a second start hands its request to the open window and leaves (3 ms); the window is raised through xcywm's IPC | `$XDG_RUNTIME_DIR/evevoid/` |
| **links** | `evevoid://open/…` and the pages of eve.xcy.cx open their twins here | the desktop entry claims `x-scheme-handler/evevoid` |
| **autostart** | an XDG autostart entry, only when you switch it on | `~/.config/autostart/` |

```sh
evevoid hooks install [--autostart]   # write the launcher manifest, the bar script and the desktop entry
evevoid hooks doctor                  # which of them are live, and why not
evevoid open MKT TRITANIUM            # or a link; hands over to the open window
evevoid bar                           # one line for the bar
evevoid notify "Hauler docked" --urgency low
```

The **XCYOS** page of the app shows the same checks live, with buttons to install, send a test card, test the badge and copy the window rule.

<p align="center"><img src="crates/evevoid/tests/snapshots/xcyos-modern-noir-dark.png" alt="The XCYOS page: window, one instance, launcher, bar widget, desktop entry and autostart, each with its state" width="100%"></p>

## Data

**The game's data is in the binary.** Nothing is downloaded and there is no database to set up. It is CCP's static data export (build 3646012), as eve.xcy.cx has it, built in as about 7 MB of tables:

| data | what |
|---|---|
| items | 29,085 types in 2,114 market groups, with eve's own type search |
| the map | 114 regions, 1,184 constellations, 8,490 systems with their places in space, 13,978 stargates, 5,210 stations |
| industry | 4,957 blueprints and reactions, 99 rigs |
| fitting | the dogma data of 7,963 types: 1,636 attributes, 2,770 effects, 450 groups |

**What is live comes from ESI's public routes**, through one client that keeps an `ETag` and `Expires` cache in memory, backs off on `420` and `429`, keeps at most six requests out at once and sends a generic `User-Agent`. There is no sign-in and no account.

| route | for |
|---|---|
| `/markets/{region}/orders/`, `/markets/{region}/history/` | an item's order book and its 90 days, in the hub you pick |
| `/markets/prices/`, `/industry/systems/` | the adjusted prices and the cost indices of an industry job |
| `/fw/systems/`, `/fw/stats/`, `/incursions/` | the war room |
| `/universe/ids/`, `/characters/affiliation/`, `/characters/{id}/`, `/universe/names/` | resolving a pasted local into pilots, corporations and alliances |

**What leaves your machine:** item and region ids for a market or industry page, and the pilot names of a local you paste. A d-scan, a probe scan, a fit and a route never leave it, and the route desk asks the network for nothing.

**What it writes:** `~/.config/evevoid/look.json` (your own look, when you do not follow oxcyde), and the hook files above, only when you ask for them. What it reads: `~/.config/xcywm/style.json`, `style.evevoid.json` and `shell.json`.

## What it runs on

<p align="center"><img src="docs/art/scope.svg" alt="Void Linux, xcyOS, Wayland, winit, egui, wgpu, Vulkan, the GPU" width="100%"></p>

The scope is a property of the build, not a sentence in a document: the event loop is Wayland's whatever the environment names, the GPU backend is Vulkan's whatever `WGPU_BACKEND` says, the program refuses to start where no Wayland compositor is named, and the binary links nothing but libc at load time. The interface is in English.

### Zen builds

<p align="center"><img src="docs/art/zen.svg" alt="One source, three builds: x86-64-v3, znver4, znver5, a launcher, and an empty bench" width="100%"></p>

The package holds the plain x86-64 build, which runs on every PC. The same source also builds three tuned ways, and `packaging/evevoid-launch` starts the best installed build that the CPU runs:

```sh
RUSTFLAGS="-C target-cpu=znver4"  cargo build --release     # Zen 4
RUSTFLAGS="-C target-cpu=znver5"  cargo build --release     # Zen 5
RUSTFLAGS="-C target-cpu=x86-64-v3" cargo build --release   # the control
```

Both Zen builds compile and run: on an AVX-512 Intel machine each one drew a picture byte for byte equal to the control's. **No speed-up is claimed**, because none was measured: that needs real Zen hardware. A UI that draws a few thousand rectangles is bound by the GPU, not by the instruction set; the flavours are there for the number-crunching (the depth walk, the fitting engine), and each one goes into the package only once it beats the plain build on the machine that matters.

## Install, build and run

On xcyOS: `oxcy pkg group add evevoid`. The package brings the loader, the Wayland and keyboard libraries and the software Vulkan device, so the window opens on a PC whose card has no Vulkan driver of its own.

From source, on Void or xcyOS, with Rust 1.92 or newer:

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

## Limits

**Not here:**
- anything that needs a sign-in: orders, wallet, characters, your own blueprints and skills;
- industry: the make-or-buy tree, invention, research, copying, a hangar to net against;
- intel: the zKillboard danger check, the dotlan feed, character lookup, portraits;
- the war room: a year of history, the insurgency, sovereignty;
- fits: editing a fit module by module, swapping modules, the damage profile and skill levels as settings, projected effects, fleet boosts, heat, comparing fits, prices;
- routes: the kill heat of each system on the way, a link to a map site, saved pairs;
- the rest of the web app's 39 modules.

**Not checked on real hardware:** speed on a Zen 4 or Zen 5 core, behaviour on real GPUs (every picture here was drawn by a software Vulkan device), a live xcywm and xcysh session (the hooks are tested against the shell's own loader and parser), and long runs against the live ESI.

## Developing

How it is built and checked, the crates, the gate and the generators are in [docs/DEVELOPING.md](docs/DEVELOPING.md). The design is in [docs/DESIGN.md](docs/DESIGN.md); the reasons behind the big choices are in [docs/adr](docs/adr).

## Licence

MIT, see [LICENSE](LICENSE). The ported theme code, the fonts, the vendored crates and the marks of EVE Online and xcyOS are covered in [NOTICE.md](NOTICE.md).

<p align="center"><img src="docs/art/logo.svg" alt="" width="64"></p>
