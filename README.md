<p align="center">
  <img src="docs/art/banner.svg" alt="evevoid: EVE Online, native. Void Linux, Wayland, Vulkan, Zen 4 and Zen 5, xcyOS." width="100%">
</p>

**evevoid** is [eve.xcy.cx](https://eve.xcy.cx) as a native app: the market, industry, intel and war desks of EVE Online, in one Rust binary that draws itself on the GPU in xcyOS's own look. It runs on Void Linux and xcyOS, on Wayland, through Vulkan, and nowhere else. There is no other build, and nothing is kept around for one.

<p align="center"><img src="docs/art/divider.svg" alt="" width="100%"></p>

## Where it stands

This is **stage 0**: the window, the look and the command line are done and checked; the desks themselves come over module by module.

| | |
|---|---|
| **Done** | the window (winit on Wayland, egui on wgpu on Vulkan) · the whole xcyOS look: 3 styles × 15 themes × dark and light, following oxcyde or kept as evevoid's own · the command line (`Ctrl+K`) with the grammar of eve.xcy.cx · the 39-module registry and home screen · the local gate |
| **Next** | the market core, ported from eve's TypeScript with parity fixtures, on baked data · the ESI client and sign-in with the secret kept in the desktop's keyring · the desks, starting with the market |
| **Not verified yet** | speed on a Zen 4 or Zen 5 core · behaviour on real GPUs (everything here was drawn by a software Vulkan device) · a live xcywm session · a real EVE sign-in |

A module that is not ported opens a page that says so and links to its web version. Nothing is pretended.

<p align="center"><img src="docs/art/proof.svg" alt="174 theme cases, 1688 commands, 135 paths, 38 pictures, 0 other backends" width="100%"></p>

## The look

evevoid does not imitate xcyOS: it draws with the same maths. The theme code of oxcyde's `xcywm-px` was ported line for line, and a test compiles the original and checks all 174 cases against the port, every theme, in every style, dark and light.

<p align="center"><img src="docs/art/styles.svg" alt="The same panel in the modern, terminal and pixel styles" width="100%"></p>

<p align="center"><img src="docs/art/themes.svg" alt="Fifteen themes, dark and light" width="100%"></p>

Everything is drawn on whole physical pixels with no anti-aliasing, so a hairline stays a hairline at any scale and a pixel-style corner stays a notch. Pixel uses Tiny5 on its own grid, terminal uses Geist Mono, modern uses Geist with Doto for the big figures.

### Where the look comes from

<p align="center"><img src="docs/art/look-contract.svg" alt="style.json feeds the follow-oxcyde switch; the result is one of three styles and fifteen themes" width="100%"></p>

With **follow oxcyde** on (the default when xcyOS is there), evevoid reads `~/.config/xcywm/style.json` (and `style.evevoid.json` for what differs here) and changes the moment the file does, through inotify: no polling, no idle cost. Evevoid never writes into `~/.config/xcywm`. Turn it off on the **Look** page and the choice is evevoid's own, kept in `~/.config/evevoid/look.json`: style, theme, dark or light, your own accent, tint and lift, high contrast, the readability guard, animations.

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

The same source builds three ways, and `packaging/evevoid-launch` starts the one that fits the CPU:

```sh
RUSTFLAGS="-C target-cpu=znver4"  cargo build --release     # Zen 4
RUSTFLAGS="-C target-cpu=znver5"  cargo build --release     # Zen 5
RUSTFLAGS="-C target-cpu=x86-64-v3" cargo build --release   # the control
```

Both Zen builds compile and run: on an AVX-512 Intel machine each one drew a picture byte for byte equal to the control's. **No speed-up is claimed**, because none was measured: that needs real Zen hardware. A UI that draws a few thousand rectangles is bound by the GPU, not by the instruction set; the flavours are there for the number-crunching that comes next (the depth engine), and each one ships only if it beats the control on the machine that matters.

## Working on it

<p align="center"><img src="docs/art/architecture.svg" alt="The workspace: evo-theme, evo-core, evo-market, evo-xcy, evo-ui, evevoid, and what proves each" width="100%"></p>

| crate | what it is |
|---|---|
| `evo-theme` | palettes, theme maths, the three styles, the look model. Pure: no window, no file |
| `evo-core` | the 39 modules and the command grammar, generated from eve's own `modules.ts`. Pure |
| `evo-market` | eve's market maths: fees and taxes by skill and standing, the order book, the depth walk that finds how many units still pay. Pure, no dependencies; checked bit for bit against eve's own `market.ts` and `depth.ts` |
| `evo-xcy` | where oxcyde's and evevoid's look files are, reading, atomic writing, the inotify watcher |
| `evo-ui` | the whole-pixel canvas and every widget, in all three styles, plus the Look page |
| `evevoid` | the window, the command line, the home screen and the module pages |
| `xtask` | the gate and the generators |

```sh
cargo xtask check      # the gate: fmt, clippy -D warnings, every test with the golden pictures, the scope check
cargo xtask scope      # only the scope check
cargo xtask pictures   # draw the golden pictures again (look at them before you commit them)
cargo xtask oracle     # rebuild the theme fixture from tools/oracle (xcywm-px's own code, compiled and run)
cargo xtask modules ../eve   # rebuild the module table and its fixture from a checkout of eve
cargo xtask market ../eve    # rebuild the market fixture: eve's own market.ts and depth.ts, executed under node
cargo xtask vendor     # rebuild vendor/ from the registry (see vendor/README.md)
cargo xtask art        # redraw docs/art from the real theme maths
```

**There is no hosted CI.** The gate is the local one, and it must pass before anything goes to `main`. Parity is proved by replaying other programs' answers, not by asserting it: `tests/fixtures/theme-oracle.json` is what xcysh's own code computes, `modules-oracle.json` and `market-oracle.json` are what eve's own code answers, and the 38 pictures in `crates/evevoid/tests/snapshots` are the app itself, drawn by Vulkan and compared pixel for pixel. The gate prefers the software Vulkan device (`mesa-vulkan-lavapipe`) for them so they are the same on every machine.

The design, with its decisions and the open questions, is in [docs/DESIGN.md](docs/DESIGN.md); the reasons behind the big choices are in [docs/adr](docs/adr).

## Packaging

`packaging/` holds the desktop entry, the icon, the launcher and a **draft, not yet built**, `xbps-src` template for Void. Package names and the template's checksum need a real run on a Void machine.

## Licence

MIT, see [LICENSE](LICENSE). The ported theme code, the fonts, the vendored crates and the marks of EVE Online and xcyOS are covered in [NOTICE.md](NOTICE.md).

<p align="center"><img src="docs/art/logo.svg" alt="" width="64"></p>
