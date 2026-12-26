# vendor

Two crates, copied from the registry, each with **one feature list changed in its `Cargo.toml` and nothing else**. They are wired in with `[patch.crates-io]` in the workspace `Cargo.toml`.

| crate | version | what is changed | why |
|---|---|---|---|
| `egui-winit` | 0.38.1 | `clipboard` no longer pulls `arboard`; it keeps `smithay-clipboard`, which is the Wayland clipboard (copy, paste, primary selection) | `arboard` compiles a second display backend on Linux whatever the features say |
| `accesskit_winit` | 0.34.3 | the default features drop `winit/x11` and keep `winit/wayland` | its defaults switch a second display backend on in winit, and nothing outside the crate can switch it off again; the screen-reader bridge is kept |

`cargo xtask vendor` rebuilds both from the registry cache and refuses if upstream's feature list is not the one it expects, so an upgrade is a conscious step: bump the versions in `xtask/src/main.rs` (`VENDORED`), read the new manifest, run it, then `cargo xtask check`. `cargo xtask scope` is what proves the result.

Drop a copy the day upstream makes the change unnecessary.
