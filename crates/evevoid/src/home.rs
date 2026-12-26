//! The home screen and the page of a module that is not ported yet.
//!
//! The home screen is the console of eve.xcy.cx in miniature: boot lines and the wordmark on the left, the console panel with things to
//! try on the right, and under them the index of every module in its group's colour, each card with its ordinal, its code, its name, what
//! it answers and the ascii wave that is its fingerprint.

use egui::text::{LayoutJob, TextWrapping};
use egui::{Sense, Ui, vec2};
use evo_core::wave::wave;
use evo_core::{GROUPS, Group, MODULES, Module};
use evo_theme::{C, Kind};
use evo_ui::cv::{col, r};
use evo_ui::vivid::{self, Domain};
use evo_ui::widgets::{self, Head, galley, head, spaced, text, text_mid, text_right};
use evo_ui::{Cv, Skin};

/// the modules that are drawn natively; every other card says it lives on the web for now
pub const NATIVE: &[&str] = &["MKT", "IND", "INTEL", "INC", "FW", "FIT", "ROUTE"];

/// what the home screen asks the app to do
#[derive(Clone, Copy)]
pub enum Go {
    Module(&'static Module),
    /// run a command line, as if typed
    Run(&'static str),
    /// put the cursor in the command line
    Palette,
}

pub fn domain_of(g: Option<Group>) -> Domain {
    match g {
        Some(Group::Ops) => Domain::Ops,
        Some(Group::Market) => Domain::Market,
        Some(Group::Industry) => Domain::Industry,
        Some(Group::Intel) => Domain::Intel,
        Some(Group::War) => Domain::War,
        Some(Group::You) => Domain::You,
        None => Domain::Home,
    }
}

/// the first screen
pub fn show(ui: &mut Ui, go: &mut Option<Go>) {
    ui.spacing_mut().item_spacing.y = 14.0;
    let wide = ui.available_width() > 980.0;
    if wide {
        let w = ui.available_width();
        let console_w = 430.0_f32.min(w * 0.4);
        let gap = 14.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let down = egui::Layout::top_down(egui::Align::Min);
            ui.allocate_ui_with_layout(vec2(w - console_w - gap, 0.0), down, hero);
            ui.allocate_ui_with_layout(vec2(console_w, 0.0), down, |ui| console(ui, go));
        });
    } else {
        hero(ui);
        console(ui, go);
    }
    index(ui, go);
}

fn hero(ui: &mut Ui) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, true, |ui| {
        let width = ui.available_width();
        let height = 236.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        let kind = sk.look.style.kind;
        let prompt = [
            ("window up", "wayland · vulkan".to_string()),
            ("look loaded", format!("{} · {}", kind.id(), if sk.look.palette.is_empty() { "own accent" } else { sk.look.palette.as_str() })),
            ("modules indexed", format!("{} · {} native", MODULES.len(), NATIVE.len())),
        ];
        let mut y = rect.min.y;
        for (a, b) in &prompt {
            let g = galley(ui, ">", &sk.faces.body, t.red);
            text(&mut cv, g, rect.min.x, y);
            let g = galley(ui, &format!("{a} · {b}"), &sk.faces.body, t.text_dim);
            let w = text(&mut cv, g, rect.min.x + 18.0, y);
            let g = spaced(ui, "ok", &sk.faces.micro, t.ok, 1.4);
            text(&mut cv, g, rect.min.x + 18.0 + w + 12.0, y + 3.0);
            y += 24.0;
        }
        // the cursor
        cv.fill(r(rect.min.x, y + 3.0, 9.0, 15.0), t.red.alpha(0.85));
        // the wordmark
        let big =
            egui::FontId::new(if kind == Kind::Pixel { 48.0 } else { 62.0 }, if kind == Kind::Pixel { evo_ui::fonts::tiny5() } else { evo_ui::fonts::doto() });
        let g = galley(ui, "EVEVOID", &big, t.text_hi);
        let gh = g.size().y;
        let top = rect.max.y - gh - 26.0;
        text(&mut cv, g, rect.min.x, top);
        let g = spaced(ui, "capsuleer operations console · gpu-accelerated", &sk.faces.micro, t.text_faint, 2.0);
        text(&mut cv, g, rect.min.x + 2.0, rect.max.y - 16.0);
        ui.painter().add(cv.finish());
    });
}

fn console(ui: &mut Ui, go: &mut Option<Go>) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, false, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        head(ui, Head { title: "console", note: "evevoid node", ..Head::default() });
        ui.add_space(4.0);
        let status = format!("window up · {} of {} desks native", NATIVE.len(), MODULES.len());
        let rows: [(&str, &str); 3] = [
            ("focus", "market depth · industry math · fittings · gate routes · live intel"),
            ("stack", "rust · wayland · vulkan · baked sde"),
            ("status", &status),
        ];
        for (k, v) in rows {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
            let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
            let g = spaced(ui, &format!("{k} ::"), &sk.faces.micro, t.text_faint, 1.2);
            text_mid(&mut cv, g, rect.min.x, rect);
            if k == "status" {
                cv.fill(r(rect.min.x + 78.0, rect.center().y - 3.0, 6.0, 6.0), t.ok);
            }
            let x = rect.min.x + if k == "status" { 92.0 } else { 78.0 };
            let g = wrapped(ui, v, &sk.faces.small, t.text, rect.max.x - x, 1);
            text_mid(&mut cv, g, x, rect);
            ui.painter().add(cv.finish());
        }
        ui.add_space(6.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        text_mid(&mut cv, spaced(ui, "try", &sk.faces.micro, t.text_faint, 1.2), rect.min.x, rect);
        ui.painter().add(cv.finish());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for cmd in ["MKT tritanium", "MKT plex", "MAP jita", "IND raven", "KILL feed"] {
                if widgets::chip_button(ui, cmd).clicked() {
                    *go = Some(Go::Run(cmd));
                }
            }
        });
        ui.add_space(8.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        let edge = if resp.hovered() { t.red } else { t.border };
        cv.fill(rect, t.code_bg);
        cv.outline(rect, edge, 1.0);
        let g = spaced(ui, "open the command line", &sk.faces.micro, if resp.hovered() { t.text_hi } else { t.text_dim }, 2.0);
        text_mid(&mut cv, g, rect.min.x + 12.0, rect);
        let key = spaced(ui, "ctrl k", &sk.faces.micro, if resp.hovered() { t.red } else { t.text_faint }, 1.2);
        let kw = key.size().x + 14.0;
        let kr = r(rect.max.x - kw - 8.0, rect.center().y - 10.0, kw, 20.0);
        cv.outline(kr, t.border.lerp(t.text_faint, 0.4), 1.0);
        widgets::text_center(&mut cv, key, kr);
        ui.painter().add(cv.finish());
        if resp.clicked() {
            *go = Some(Go::Palette);
        }
    });
}

fn index(ui: &mut Ui, go: &mut Option<Go>) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, false, |ui| {
        head(ui, Head { n: Some(1), title: "module index", note: &format!("{} surfaces · one command grammar", MODULES.len()), ..Head::default() });
        ui.add_space(6.0);
        let mut ordinal = 0usize;
        for (group, label) in GROUPS {
            let mods: Vec<&'static Module> = MODULES.iter().filter(|m| m.group == Some(*group)).collect();
            if mods.is_empty() {
                continue;
            }
            let tone = vivid::colour(&t, domain_of(Some(*group)));
            group_label(ui, label, mods.len(), tone);
            let gap = 8.0;
            let avail = ui.available_width();
            let columns = (((avail + gap) / (248.0 + gap)).floor() as usize).clamp(1, 4);
            let w = ((avail - gap * (columns as f32 - 1.0)) / columns as f32).floor();
            for row in mods.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for m in row {
                        ordinal += 1;
                        if card(ui, vec2(w, 62.0), m, ordinal, tone).clicked() {
                            *go = Some(Go::Module(m));
                        }
                    }
                });
                ui.add_space(2.0);
            }
            ui.add_space(8.0);
        }
    });
}

/// `// NAVIGATION ─────────── 3`: the group's name leans into its colour and runs a hairline to the edge
fn group_label(ui: &mut Ui, label: &str, n: usize, tone: C) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let ink = tone.lerp(t.text_dim, 0.45);
    let slashes = galley(ui, "//", &sk.faces.small, ink.alpha(0.7));
    let mut x = rect.min.x + text_mid(&mut cv, slashes, rect.min.x, rect) + 8.0;
    let g = spaced(ui, label, &sk.faces.micro, ink, 2.0);
    x += text_mid(&mut cv, g, x, rect) + 10.0;
    let count = galley(ui, &n.to_string(), &sk.faces.small, t.text_faint);
    let cw = count.size().x;
    cv.wash_h(r(x, rect.center().y, (rect.max.x - cw - 12.0 - x).max(0.0), 1.0), t.border.lerp(t.text_faint, 0.3), t.border.alpha(0.0));
    text_right(&mut cv, count, rect);
    ui.painter().add(cv.finish());
}

fn wrapped(ui: &Ui, text_: &str, font: &egui::FontId, c: C, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(text_.to_string(), egui::TextFormat::simple(font.clone(), col(c)));
    job.wrap = TextWrapping { max_width: width.max(1.0), max_rows: rows, break_anywhere: false, overflow_character: Some('…') };
    ui.painter().layout_job(job)
}

/// one module: ordinal, code, name, what it answers, and its wave; the group's colour leans in from the left
fn card(ui: &mut Ui, size: egui::Vec2, m: &'static Module, n: usize, tone: C) -> egui::Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = resp.hovered();
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    cv.fill(rect, evo_ui::backdrop::tile_plate(ui.ctx(), if hov { t.surface_hi } else { t.surface }, t.panel));
    cv.wash_h(r(rect.min.x, rect.min.y, (rect.width() * 0.62).floor(), rect.height()), tone.alpha(if hov { 0.16 } else { 0.095 }), tone.alpha(0.0));
    cv.wash_v(r(rect.min.x, rect.min.y, 2.0, rect.height()), tone.alpha(if hov { 1.0 } else { 0.6 }), tone.alpha(if hov { 0.5 } else { 0.0 }));
    cv.outline(rect, if hov { t.border.lerp(tone, 0.45) } else { t.border }, 1.0);
    let pad = 14.0;
    let row1 = r(rect.min.x, rect.min.y + 6.0, rect.width(), 24.0);
    let g = galley(ui, &format!("{n:02}"), &sk.faces.micro, t.text_faint);
    let mut x = rect.min.x + pad;
    x += text_mid(&mut cv, g, x, row1) + 10.0;
    let ink = if hov { tone.lerp(t.text_hi, 0.25) } else { t.text_hi };
    let g = spaced(ui, m.code, &sk.faces.body, ink, 1.6);
    x += text_mid(&mut cv, g, x, row1) + 10.0;
    let native = NATIVE.contains(&m.code);
    let tag = if native { "native" } else { "web" };
    let tg = spaced(ui, tag, &sk.faces.micro, if native { t.ok } else { t.text_faint }, 1.2);
    let tw = tg.size().x;
    text_right(&mut cv, tg, r(row1.min.x, row1.min.y, row1.width() - 10.0, row1.height()));
    let g = spaced(ui, m.name, &sk.faces.micro, t.text_dim, 1.6);
    let room = rect.max.x - 10.0 - tw - 10.0 - x;
    if g.size().x <= room {
        text_mid(&mut cv, g, x, row1);
    }
    // the second line: what it answers, and the wave
    let row2 = r(rect.min.x, rect.min.y + 32.0, rect.width(), 22.0);
    let wave_w = 14.0 * 6.0;
    let g = wrapped(ui, m.desc, &sk.faces.micro, t.text_faint, rect.width() - pad - wave_w - 22.0, 1);
    text_mid(&mut cv, g, rect.min.x + pad, row2);
    wave_line(&mut cv, &wave(m.code, 14), rect.max.x - wave_w - 10.0, row2.center().y + 4.0, if hov { tone.alpha(0.85) } else { t.text_faint.alpha(0.4) });
    ui.painter().add(cv.finish());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// the wave as pixels: six to a glyph, flat strokes one pixel thick, a rise or a fall one step a pixel
fn wave_line(cv: &mut Cv, w: &str, x: f32, base: f32, c: C) {
    let high = base - 6.0;
    let mut x = x;
    for g in w.chars() {
        match g {
            '_' => cv.fill(r(x, base, 6.0, 1.0), c),
            '‾' => cv.fill(r(x, high, 6.0, 1.0), c),
            '/' => (0..6).for_each(|k| cv.fill(r(x + k as f32, base - k as f32, 1.0, 1.0), c)),
            _ => (0..6).for_each(|k| cv.fill(r(x + k as f32, high + k as f32, 1.0, 1.0), c)),
        }
        x += 6.0;
    }
}

/// a module this build does not have yet: what it is, what was typed after its code, and where it lives meanwhile
pub fn module_page(ui: &mut Ui, m: &'static Module, arg: &str) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.spacing_mut().item_spacing.y = 14.0;
    widgets::panel(ui, true, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::hover());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        let g = spaced(ui, m.code, &sk.faces.body, t.red, 3.0);
        let w = text(&mut cv, g, rect.min.x, rect.min.y);
        if let Some(group) = m.group {
            let g = spaced(ui, &format!(":: {}", group.label()), &sk.faces.micro, t.text_faint, 1.6);
            text(&mut cv, g, rect.min.x + w + 14.0, rect.min.y + 3.0);
        }
        let g = galley(ui, m.name, &sk.faces.head, t.text_hi);
        text(&mut cv, g, rect.min.x, rect.min.y + 24.0);
        let g = galley(ui, m.desc, &sk.faces.body, t.text_dim);
        text(&mut cv, g, rect.min.x, rect.min.y + 58.0);
        ui.painter().add(cv.finish());
    });
    widgets::panel(ui, false, |ui| {
        head(ui, Head { n: Some(1), title: "status", note: "not native yet", ..Head::default() });
        ui.add_space(6.0);
        let mut lines = vec![format!("{} is not ported to the native app yet.", m.name)];
        if !arg.is_empty() {
            lines.push(format!("You asked for: {arg}"));
        }
        lines.push(format!("It is live on the web at eve.xcy.cx{}", m.path));
        for l in lines {
            ui.label(egui::RichText::new(l).color(col(t.text_dim)));
        }
    });
}
