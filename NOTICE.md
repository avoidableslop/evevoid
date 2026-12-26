# Notice

evevoid is MIT licensed ([LICENSE](LICENSE)). It carries, or is built from, the following.

## Code from oxcyde

`crates/evo-theme/src/theme.rs` and `style.rs`, and the drawing primitives in `crates/evo-ui/src/cv.rs`, are ported from **xcywm-px**, the drawing library of oxcyde, the xcyOS desktop (MIT). The theme maths is the original's, line for line; `tools/oracle/orig/` keeps the two original files, unchanged, so that the port can be checked against them (`cargo xtask oracle`, `crates/evo-theme/tests/oracle.rs`).

`tools/oracle-hooks/orig/` keeps, unchanged, the manifest loader of oxcyde's shell (`integrations.rs`), the stock launcher manifests, the line parser of its bar scripts (an excerpt of `plugins.rs`) and `paths.rs` of `xcywm-px`, all MIT, so that what evevoid writes for the shell can be checked by the shell's own code (`cargo xtask hooks`, `crates/evo-hooks/tests/hooks.rs`). evevoid speaks oxcyde's documented wire protocols (the D-Bus interfaces and xcywm's line-based IPC) and does not link its GPL-licensed IPC crate.

## Fonts

Bundled in `crates/evo-ui/assets/fonts`, each under the SIL Open Font License 1.1; the licence texts sit beside the files.

| font | used for | licence text |
|---|---|---|
| Tiny5 | the pixel style | `OFL-Tiny5.txt` |
| Geist, Geist Mono | the modern and terminal styles | `OFL-Geist.txt` |
| Doto | big dot-matrix figures | `OFL-Doto.txt` |
| Noto Sans | glyphs the others lack | `OFL-NotoSans.txt` |

## Vendored crates

`vendor/egui-winit` and `vendor/accesskit_winit` are the published crates (MIT or Apache-2.0, their licence files are inside) with one feature list changed in each `Cargo.toml`. See [vendor/README.md](vendor/README.md).

## Marks

EVE Online and the EVE logo are registered trademarks of CCP hf. evevoid is an independent tool and is not made, endorsed or supported by CCP. Game data and images belong to CCP.

xcyOS, oxcyde and the imp mark are the names of the xcyOS project; evevoid says that it is made for xcyOS and does not present itself as part of it.
