# Changelog

## Unreleased: stage 1, market core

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
