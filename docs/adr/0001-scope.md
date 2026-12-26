# 0001: Void, Wayland, Vulkan, xcyOS

**Decided** by xCy, 2026-12-26: "full void only, wayland only, linux only, xcyOS native", and "fully cut all crap, bloat and scope" for everything else.

evevoid is built for one place. The decision is kept in the build, not in a sentence:

- the crate does not compile for another OS (`compile_error!`);
- winit is built with Wayland only, wgpu with Vulkan only, and the event loop and backend are pinned in code so the environment cannot change them;
- it refuses to start where no Wayland compositor is named;
- `cargo xtask scope` fails the gate if the dependency tree, the sources or the binary's load-time libraries say otherwise;
- two upstream crates whose defaults would add a second display backend are vendored with one feature list changed (ADR 0005);
- packaging is Void's: `xbps-src`, a desktop entry, an icon, the launcher. Nothing else.

**Consequence:** there is no fallback to explain, test or carry.
