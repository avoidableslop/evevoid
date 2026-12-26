# 0005: two vendored crates

`accesskit_winit` enables a second display backend in winit through its own default features, and `egui-winit`'s `clipboard` feature pulls `arboard`, which compiles one on Linux whatever else is set. Cargo cannot switch a dependency's default features off from outside.

Both are copied into `vendor/` and wired in with `[patch.crates-io]`, each with **one feature list changed**: `accesskit_winit` keeps the screen-reader bridge and Wayland only; `egui-winit` keeps the Wayland clipboard (`smithay-clipboard`). `cargo xtask vendor` regenerates them from the registry and refuses if upstream's list is not what it expects; `cargo xtask scope` proves the dependency tree has nothing else in it.

**Alternatives dropped:** losing the clipboard and the screen-reader bridge (worse for users), or patching in a fork (more to keep up).
