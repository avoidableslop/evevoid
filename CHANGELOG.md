# Changelog

## Unreleased: stage 1, market core and the xcyOS integration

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
