//! `cargo xtask`: the local gate and the generators. There is no hosted CI (xCy's rule); this is what stands in its place, and it is
//! what has to pass before anything is pushed to main.
//!
//!   cargo xtask check      fmt, clippy, every test (with the golden pictures), and the scope check below
//!   cargo xtask launcher   the launcher picks the right build on invented CPUs
//!   cargo xtask scope      Void / Wayland / Linux / xcyOS only: the dependency tree, the sources and the binary say so
//!   cargo xtask pictures   draw the golden pictures again (then look at them before committing)
//!   cargo xtask oracle     rebuild the theme fixture from tools/oracle (compiles xcywm-px's own theme.rs)
//!   cargo xtask modules DIR  rebuild the module table and its fixture from the eve checkout at DIR
//!   cargo xtask sde DIR    bake the game data (types, groups, regions, systems, stations, the map of places and stargates) and its search oracle from the eve checkout at DIR
//!   cargo xtask industry DIR  bake the blueprints and rigs and rebuild the industry fixtures by running eve's industry code from the checkout at DIR
//!   cargo xtask intel DIR  rebuild the intel fixture by running eve's own paste parsers (src/lib/eve/intel.ts) from the checkout at DIR
//!   cargo xtask war DIR    rebuild the war room fixture by running eve's own faction-warfare board (src/server/services/fw.ts) and security display (format.ts) from the checkout at DIR
//!   cargo xtask fit DIR    rebuild the fitting fixture by running eve's own fitting engine (src/lib/fit) on over a thousand fits and pastes from the checkout at DIR
//!   cargo xtask route DIR  rebuild the route fixture by running eve's own route planner (src/lib/eve/route-graph.ts, jump.ts) on the real map and on made-up ones from the checkout at DIR
//!   cargo xtask esi DIR    rebuild the books and histories in ESI's shape that eve's own mock ESI makes, for the client's tests
//!   cargo xtask format DIR rebuild the number-format fixture by running eve's own format.ts from the checkout at DIR
//!   cargo xtask wave DIR   rebuild the module-card wave fixture by running eve's own wave.ts from the checkout at DIR
//!   cargo xtask hooks      rebuild the shell fixture: what xcysh's own loader and parser make of evevoid's manifest and bar lines
//!   cargo xtask vendor     rebuild vendor/ from the registry (see vendor/README.md)
//!   cargo xtask art        draw docs/art/*.svg from the real theme maths

mod art;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

type Res = Result<(), String>;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let what = args.next().unwrap_or_else(|| "check".into());
    let rest: Vec<String> = args.collect();
    let r = match what.as_str() {
        "check" => check(),
        "scope" => scope(),
        "pictures" => pictures(true),
        "oracle" => oracle(),
        "modules" => modules(&rest),
        "market" => market(&rest),
        "sde" => node_with_eve("sde", "tools/gen-sde.mjs", &rest),
        "industry" => node_with_eve("industry", "tools/gen-industry.mjs", &rest),
        "intel" => node_with_eve("intel", "tools/gen-intel.mjs", &rest),
        "war" => node_with_eve("war", "tools/gen-war.mjs", &rest),
        "fit" => node_with_eve("fit", "tools/gen-fit.mjs", &rest),
        "route" => node_with_eve("route", "tools/gen-route.mjs", &rest),
        "esi" => node_with_eve("esi", "tools/gen-esi-fixtures.mjs", &rest),
        "format" => node_with_eve("format", "tools/gen-format.mjs", &rest),
        "wave" => node_with_eve("wave", "tools/gen-wave.mjs", &rest),
        "hooks" => hooks(),
        "launcher" => launcher(),
        "vendor" => vendor(),
        "art" => art::run(&root()),
        _ => Err(format!("unknown task {what:?}; see the top of xtask/src/main.rs")),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("\nxtask {what}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask sits in the workspace").to_path_buf()
}

fn step(title: &str) {
    println!("\n== {title}");
}

fn run(cmd: &mut Command) -> Res {
    let shown = format!("{cmd:?}");
    let status = cmd.current_dir(root()).status().map_err(|e| format!("cannot start {shown}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{shown} failed ({status})")) }
}

fn output(cmd: &mut Command) -> Result<String, String> {
    let shown = format!("{cmd:?}");
    let o = cmd.current_dir(root()).output().map_err(|e| format!("cannot start {shown}: {e}"))?;
    if !o.status.success() {
        return Err(format!("{shown} failed: {}", String::from_utf8_lossy(&o.stderr)));
    }
    String::from_utf8(o.stdout).map_err(|e| e.to_string())
}

fn cargo(args: &[&str]) -> Command {
    let mut c = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    c.args(args);
    c
}

fn check() -> Res {
    step("format");
    run(&mut cargo(&["fmt", "--all", "--check"]))?;
    step("clippy, every target, warnings are errors");
    run(&mut cargo(&["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"]))?;
    step("tests (unit, parity against eve and xcysh, golden pictures)");
    pictures(false)?;
    step("launcher");
    launcher()?;
    step("scope");
    scope()?;
    println!("\ngate passed");
    Ok(())
}

/// the golden pictures want a Vulkan device; the software one (lavapipe) is the same on every machine, so it is preferred
fn pictures(update: bool) -> Res {
    let mut c = cargo(&["test", "--workspace"]);
    let lvp = Path::new("/usr/share/vulkan/icd.d/lvp_icd.json");
    if std::env::var_os("VK_ICD_FILENAMES").is_none() && lvp.exists() {
        c.env("VK_ICD_FILENAMES", lvp);
    } else if std::env::var_os("VK_ICD_FILENAMES").is_none() {
        println!("no lavapipe (mesa-vulkan-lavapipe) here: the pictures are drawn by this machine's GPU, and a driver can move a pixel");
    }
    c.env("WGPU_BACKEND", "vulkan");
    if update {
        c.env("UPDATE_SNAPSHOTS", "true");
    }
    run(&mut c)
}

fn oracle() -> Res {
    step("theme oracle: xcywm-px's own code, compiled and run");
    let out = output(Command::new("cargo").args(["run", "--quiet", "--release", "--manifest-path", "tools/oracle/Cargo.toml"]))?;
    fs::write(root().join("crates/evo-theme/tests/fixtures/theme-oracle.json"), out).map_err(|e| e.to_string())
}

fn modules(rest: &[String]) -> Res {
    let dir = rest.first().ok_or("cargo xtask modules DIR, where DIR is the eve checkout")?;
    run(Command::new("node").args(["tools/gen-modules.mjs", dir]))
}

fn node_with_eve(task: &str, script: &str, rest: &[String]) -> Res {
    let dir = rest.first().ok_or_else(|| format!("cargo xtask {task} DIR, where DIR is the eve checkout"))?;
    run(Command::new("node").args([script, dir]))
}

fn market(rest: &[String]) -> Res {
    let dir = rest.first().ok_or("cargo xtask market DIR, where DIR is the eve checkout")?;
    run(Command::new("node").args(["tools/gen-market.mjs", dir]))
}

/// the times a bar line is made for: either side of every edge of the countdown (a midnight UTC, then offsets into the day)
pub const HOOK_TIMES: [u64; 10] = [
    1_798_243_200,
    1_798_243_200 + 9 * 3600 + 59 * 60 + 59,
    1_798_243_200 + 10 * 3600,
    1_798_243_200 + 10 * 3600 + 1,
    1_798_243_200 + 10 * 3600 + 30 * 60,
    1_798_243_200 + 10 * 3600 + 59 * 60,
    1_798_243_200 + 10 * 3600 + 59 * 60 + 59,
    1_798_243_200 + 11 * 3600,
    1_798_243_200 + 11 * 3600 + 1,
    1_798_243_200 + 23 * 3600 + 59 * 60,
];

/// oxcyde's shell loads `integrations/evevoid.json` and parses a bar script's lines with its own code; tools/oracle-hooks compiles exactly that
/// code, so the verdict stored here is the shell's, not ours
fn hooks() -> Res {
    step("hooks oracle: the shell's manifest loader and bar-line parser, compiled and run");
    let dir = root().join("target/hooks-oracle");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("integrations")).map_err(|e| e.to_string())?;
    let manifest = evo_hooks::manifest::text();
    fs::write(dir.join("integrations/evevoid.json"), &manifest).map_err(|e| e.to_string())?;
    let lines: Vec<String> = HOOK_TIMES.iter().map(|t| evo_hooks::bar::line(*t).json()).collect();
    fs::write(dir.join("bar-lines.txt"), lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    let out = output(Command::new("cargo").args(["run", "--quiet", "--release", "--manifest-path", "tools/oracle-hooks/Cargo.toml", "--"]).arg(&dir))?;
    let verdict: serde_json::Value = serde_json::from_str(&out).map_err(|e| format!("the oracle's answer is not JSON: {e}"))?;
    let fixture = serde_json::json!({ "times": HOOK_TIMES, "manifest": manifest, "lines": lines, "verdict": verdict });
    let text = serde_json::to_string_pretty(&fixture).map_err(|e| e.to_string())? + "\n";
    fs::write(root().join("crates/evo-hooks/tests/fixtures/shell-oracle.json"), text).map_err(|e| e.to_string())
}

// ---- launcher --------------------------------------------------------------------------------------------------------------

const FLAGS_V3: &str = "avx2 bmi1 bmi2 fma movbe abm f16c";
const FLAGS_ZEN4: &str = "avx512f avx512bw avx512vl avx512_bf16 avx512vbmi";

/// packaging/evevoid-launch picks a build from /proc/cpuinfo: tried on invented cpuinfos, since no Zen core is at hand
fn launcher() -> Res {
    let dir = root().join("target/launcher-test");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let cases: [(&str, &str, &str, Option<&str>); 6] = [
        ("AuthenticAMD", &format!("{FLAGS_V3} {FLAGS_ZEN4} avx512_vp2intersect"), "znver5", Some("znver5")),
        ("AuthenticAMD", &format!("{FLAGS_V3} {FLAGS_ZEN4}"), "znver4", Some("znver4")),
        ("GenuineIntel", &format!("{FLAGS_V3} {FLAGS_ZEN4} avx512_vp2intersect"), "v3", None),
        ("AuthenticAMD", &format!("{FLAGS_V3} {FLAGS_ZEN4} avx512_vp2intersect"), "v3", Some("v3")),
        ("AuthenticAMD", "sse4_2 popcnt", "x86-64", None),
        ("AuthenticAMD", &format!("{FLAGS_V3} {FLAGS_ZEN4} avx512_vp2intersect"), "x86-64", Some("x86-64")),
    ];
    for (i, (vendor, flags, want, installed)) in cases.iter().enumerate() {
        let info = dir.join(format!("cpuinfo-{i}"));
        fs::write(&info, format!("vendor_id\t: {vendor}\nflags\t\t: {flags}\n")).map_err(|e| e.to_string())?;
        // a library directory with the flavours that are "installed"
        let lib = dir.join(format!("lib-{i}"));
        fs::create_dir_all(&lib).map_err(|e| e.to_string())?;
        for f in ["x86-64", "v3", "znver4", "znver5"] {
            if installed.is_none_or(|only| only == f || f == "x86-64") {
                let bin = lib.join(format!("evevoid-{f}"));
                fs::write(&bin, "#!/bin/sh\n").map_err(|e| e.to_string())?;
                run(Command::new("chmod").arg("+x").arg(&bin))?;
            }
        }
        let out = Command::new("sh")
            .arg("packaging/evevoid-launch")
            .env("EVEVOID_CPUINFO", &info)
            .env("EVEVOID_LIBDIR", &lib)
            .env("EVEVOID_PRINT_FLAVOUR", "1")
            .env_remove("EVEVOID_FLAVOUR")
            .current_dir(root())
            .output()
            .map_err(|e| e.to_string())?;
        let got = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if got != *want {
            return Err(format!("launcher case {i}: wanted {want}, got {got:?}"));
        }
    }
    println!("launcher picks the right build on 6 invented CPUs");
    Ok(())
}

// ---- scope -----------------------------------------------------------------------------------------------------------------

/// crates that only exist to draw on, or talk to, something that is not Wayland, not Vulkan or not Linux
const FORBIDDEN: &[&str] = &[
    "x11-dl",
    "x11rb",
    "x11rb-protocol",
    "xcb",
    "as-raw-xcb-connection",
    "xkbcommon-x11",
    "arboard",
    "glow",
    "glutin",
    "glutin-winit",
    "glutin_egl_sys",
    "glutin_glx_sys",
    "khronos-egl",
    "gl_generator",
    "web-sys",
    "js-sys",
    "wasm-bindgen",
    "android-activity",
    "ndk",
    "core-foundation",
    "core-graphics",
    "cocoa",
    "metal",
    "d3d12",
    "winapi",
];
const FORBIDDEN_PREFIX: &[&str] = &["objc2", "windows", "wasm-bindgen-"];
const WGPU_BACKENDS_NOT_WANTED: &[&str] = &["gles", "metal", "dx12", "webgl", "webgpu", "angle", "vulkan-portability", "noop"];
/// what the binary may link at load time: libc and the runtime; the rest (Wayland, xkbcommon, Vulkan) is opened by name at start
const MAY_LINK: &[&str] = &["libc.so", "libm.so", "libgcc_s.so", "ld-linux", "libdl.so", "libpthread.so", "librt.so"];

fn scope() -> Res {
    let mut bad: Vec<String> = Vec::new();

    step("the dependency tree: nothing for X11, GL, EGL or another OS");
    let tree = output(&mut cargo(&["tree", "-p", "evevoid", "-e", "normal", "--prefix", "none", "-f", "{p}|{f}"]))?;
    let mut wayland = false;
    let mut vulkan = false;
    for line in tree.lines() {
        let (pkg, feats) = line.split_once('|').unwrap_or((line, ""));
        let name = pkg.split_whitespace().next().unwrap_or("");
        if FORBIDDEN.contains(&name) || FORBIDDEN_PREFIX.iter().any(|p| name.starts_with(p)) {
            bad.push(format!("dependency {name} is for a platform evevoid does not run on"));
        }
        let feats: Vec<&str> = feats.split(',').map(str::trim).collect();
        match name {
            "winit" => {
                wayland |= feats.contains(&"wayland");
                if feats.contains(&"x11") {
                    bad.push("winit is built with its x11 feature".into());
                }
            }
            "wgpu" => {
                vulkan |= feats.contains(&"vulkan");
                for f in WGPU_BACKENDS_NOT_WANTED {
                    if feats.contains(f) {
                        bad.push(format!("wgpu is built with its {f} backend"));
                    }
                }
            }
            _ => {}
        }
    }
    if !wayland {
        bad.push("winit is not built with wayland".into());
    }
    if !vulkan {
        bad.push("wgpu is not built with vulkan".into());
    }

    step("the sources: Linux only, Wayland event loop, Vulkan backend");
    let main_rs = fs::read_to_string(root().join("crates/evevoid/src/main.rs")).map_err(|e| e.to_string())?;
    for (needle, why) in [
        ("compile_error!", "a build for another OS must not compile"),
        ("with_wayland()", "the event loop must be Wayland, whatever DISPLAY says"),
        ("Backends::VULKAN", "the GPU backend must be Vulkan, whatever WGPU_BACKEND says"),
        ("WAYLAND_DISPLAY", "it must refuse to start without a Wayland compositor"),
    ] {
        if !main_rs.contains(needle) {
            bad.push(format!("crates/evevoid/src/main.rs lost `{needle}`: {why}"));
        }
    }

    step("the binary: nothing linked at load time but libc");
    run(&mut cargo(&["build", "-p", "evevoid"]))?;
    let bin = root().join("target/debug/evevoid");
    match Command::new("readelf").arg("-d").arg(&bin).output() {
        Ok(o) if o.status.success() => {
            for line in String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.contains("(NEEDED)")) {
                let lib = line.split('[').nth(1).and_then(|s| s.split(']').next()).unwrap_or("");
                if !MAY_LINK.iter().any(|ok| lib.starts_with(ok)) {
                    bad.push(format!("the binary links {lib} at load time"));
                }
            }
        }
        _ => bad.push("readelf (binutils) is needed to look at the binary, and did not run".into()),
    }

    bad.sort();
    bad.dedup();
    if bad.is_empty() {
        println!("scope holds");
        Ok(())
    } else {
        Err(format!("scope broken:\n  - {}", bad.join("\n  - ")))
    }
}

// ---- vendor ----------------------------------------------------------------------------------------------------------------

/// (crate, version, text upstream has, text evevoid has instead). Nothing else differs from the published crate.
const VENDORED: &[(&str, &str, &str, &str)] = &[
    (
        "egui-winit",
        "0.38.1",
        "clipboard = [\n    \"arboard\",\n    \"bytemuck\",\n    \"smithay-clipboard\",\n]",
        "clipboard = [\n    \"bytemuck\",\n    \"smithay-clipboard\",\n]",
    ),
    (
        "accesskit_winit",
        "0.34.3",
        "default = [\n    \"accesskit_unix\",\n    \"async-io\",\n    \"rwh_06\",\n    \"winit/x11\",\n    \"winit/wayland\",\n]",
        "default = [\n    \"accesskit_unix\",\n    \"async-io\",\n    \"rwh_06\",\n    \"winit/wayland\",\n]",
    ),
];

fn vendor() -> Res {
    let home =
        std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cargo"))).ok_or("no CARGO_HOME")?;
    let registry = home.join("registry/src");
    for (name, version, upstream, ours) in VENDORED {
        let dir = fs::read_dir(&registry)
            .map_err(|e| format!("{}: {e}", registry.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path().join(format!("{name}-{version}")))
            .find(|p| p.is_dir())
            .ok_or_else(|| format!("{name} {version} is not in the registry cache: cargo fetch first"))?;
        let to = root().join("vendor").join(name);
        if to.exists() {
            fs::remove_dir_all(&to).map_err(|e| e.to_string())?;
        }
        copy_tree(&dir, &to)?;
        for junk in ["Cargo.lock", ".cargo_vcs_info.json", "Cargo.toml.orig"] {
            let _ = fs::remove_file(to.join(junk));
        }
        let manifest = to.join("Cargo.toml");
        let text = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
        if !text.contains(upstream) {
            return Err(format!("{name} {version}: the feature list upstream is not what this task expects; read the new manifest before changing the patch"));
        }
        fs::write(&manifest, text.replacen(upstream, ours, 1)).map_err(|e| e.to_string())?;
        println!("vendored {name} {version}");
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Res {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for e in fs::read_dir(from).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_tree(&src, &dst)?;
        } else {
            fs::copy(&src, &dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
