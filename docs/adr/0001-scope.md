# 0001: Void, Wayland, Vulkan, xcyOS

evevoid is built for one place: Void Linux, Wayland, Vulkan and xcyOS, with no other OS, display server, distribution or init system in the build or the sources. The decision is kept in the build, not in a sentence:

- the crate does not compile for another OS (`compile_error!`);
- winit is built with Wayland only, wgpu with Vulkan only, and the event loop and backend are pinned in code so the environment cannot change them;
- it refuses to start where no Wayland compositor is named;
- `cargo xtask scope` fails the gate if the dependency tree, the sources or the binary's load-time libraries say otherwise;
- two upstream crates whose defaults would add a second display backend are vendored with one feature list changed (ADR 0005);
- packaging is Void's: `xbps-src`, a desktop entry, an icon, the launcher. Nothing else.

**Consequence:** there is no fallback to explain, test or carry.
