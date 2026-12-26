//! Opens the window. `evevoid --shot out.png [--view home|look|MKT] [--style modern|terminal|pixel] [--theme noir…] [--light] [--size 1180x760]`
//! draws one frame of one look and exits: the same code the window runs, for pictures and for checking a look without changing the person's.

#[cfg(not(target_os = "linux"))]
compile_error!("evevoid is for xcyOS: Linux, on Wayland. There is no other build.");

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use eframe::{egui, egui_wgpu, wgpu};
use evevoid::{App, View, app::Options};

struct Args {
    shot: Option<String>,
    view: Option<String>,
    style: Option<String>,
    theme: Option<String>,
    light: bool,
    size: (f32, f32),
}

fn args() -> Result<Args, String> {
    let mut a = Args { shot: None, view: None, style: None, theme: None, light: false, size: (1180.0, 760.0) };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut val = |what: &str| it.next().ok_or_else(|| format!("{k} needs {what}"));
        match k.as_str() {
            "--shot" => a.shot = Some(val("a file name")?),
            "--view" => a.view = Some(val("home, look or a module code")?),
            "--style" => a.style = Some(val("modern, terminal or pixel")?),
            "--theme" => a.theme = Some(val("a theme name")?),
            "--light" => a.light = true,
            "--size" => {
                let s = val("WxH")?;
                let (w, h) = s.split_once('x').ok_or("--size is WIDTHxHEIGHT")?;
                a.size = (w.parse().map_err(|_| "--size: a width")?, h.parse().map_err(|_| "--size: a height")?);
            }
            "--help" | "-h" => return Err("evevoid [--shot FILE] [--view home|look|CODE] [--style S] [--theme T] [--light] [--size WxH]".into()),
            other => return Err(format!("unknown argument {other}; try --help")),
        }
    }
    Ok(a)
}

fn main() -> eframe::Result {
    let a = match args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    if std::env::var_os("WAYLAND_DISPLAY").is_none_or(|v| v.is_empty()) {
        eprintln!("evevoid draws on Wayland only, and WAYLAND_DISPLAY names no compositor. Start it from an oxcyde (xcywm) session.");
        std::process::exit(1);
    }
    let opts = eframe::NativeOptions {
        // the Wayland connection, whatever else the environment names
        event_loop_builder: Some(Box::new(|b| {
            use winit::platform::wayland::EventLoopBuilderExtWayland;
            b.with_wayland();
        })),
        // Vulkan, and nothing else: not what WGPU_BACKEND says, and wgpu is built without the others
        wgpu_options: {
            let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
            setup.instance_descriptor.backends = wgpu::Backends::VULKAN;
            egui_wgpu::WgpuConfiguration { wgpu_setup: egui_wgpu::WgpuSetup::CreateNew(setup), ..Default::default() }
        },
        viewport: egui::ViewportBuilder::default()
            .with_title("evevoid")
            .with_app_id("cx.xcy.evevoid")
            .with_inner_size([a.size.0, a.size.1])
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };
    let frames = Arc::new(AtomicU8::new(0));
    eframe::run_native(
        "evevoid",
        opts,
        Box::new(move |cc| {
            let mut o = Options::default();
            if a.style.is_some() || a.theme.is_some() || a.light || a.shot.is_some() {
                let mut s = evo_theme::Settings::default();
                if let Some(k) = a.style.as_deref().and_then(evo_theme::Kind::from_id) {
                    s.kind = k;
                }
                if let Some(t) = &a.theme {
                    s.palette = evo_theme::Preset::of(t).id.to_string();
                }
                s.light = Some(a.light);
                o.fixed = Some(s);
            }
            o.view = a.view.as_deref().map(|v| match v {
                "home" => View::Home,
                "look" => View::Look,
                code => evo_core::resolve_command(code).map(|(m, arg)| View::Module(m, arg)).unwrap_or(View::Home),
            });
            let app = App::new(&cc.egui_ctx, o);
            Ok(Box::new(Shot { app, shot: a.shot.clone(), frames: frames.clone() }))
        }),
    )
}

/// the app, and when a picture was asked for, the picture of its third frame (the first two lay out and load fonts)
struct Shot {
    app: App,
    shot: Option<String>,
    frames: Arc<AtomicU8>,
}

impl eframe::App for Shot {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui, frame);
        let Some(path) = self.shot.clone() else { return };
        let n = self.frames.fetch_add(1, Ordering::Relaxed);
        let ctx = ui.ctx().clone();
        if n < 3 {
            ctx.request_repaint();
        } else if n == 3 {
            let done = ctx.clone();
            ctx.request_screenshot(move |img| {
                let (w, h) = (img.resolution()[0] as u32, img.resolution()[1] as u32);
                let raw: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                match image::save_buffer(&path, &raw, w, h, image::ColorType::Rgba8) {
                    Ok(()) => eprintln!("wrote {path} ({w}x{h})"),
                    Err(e) => eprintln!("could not write {path}: {e}"),
                }
                done.send_viewport_cmd(egui::ViewportCommand::Close);
            });
            ctx.request_repaint();
        }
    }
}
