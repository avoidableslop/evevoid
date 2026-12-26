//! The home screen and the page of a module that is not ported yet.

use egui::text::{LayoutJob, TextWrapping};
use egui::{Ui, vec2};
use evo_core::{GROUPS, MODULES, Module};
use evo_ui::cv::col;
use evo_ui::widgets::{self, galley, label_galley, text};
use evo_ui::{Cv, Skin};

/// the first screen: what this is, how to move, and every module by group
pub fn show(ui: &mut Ui, go: &mut Option<&'static Module>) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.spacing_mut().item_spacing.y = 12.0;
    widgets::panel(ui, true, |ui| {
        let width = ui.available_width();
        // the lines wrap to the panel, so each is laid out first and the panel is as tall as they come out
        let title = galley(ui, "EVEVOID", &sk.faces.figure, t.text);
        let intro = format!("EVE Online, native. {} modules; press Ctrl+K and type a command: MKT TRITANIUM, MAP JITA, LOOK.", MODULES.len());
        let intro = wrapped(ui, &intro, &sk.faces.body, t.text_dim, width, 3);
        let more =
            "The market, industry, intel and war desks of eve.xcy.cx come over module by module; this build ships the window, the look and the command line.";
        let more = wrapped(ui, more, &sk.faces.small, t.text_faint, width, 3);
        let (y_intro, gap) = (52.0, 6.0);
        let height = y_intro + intro.size().y + gap + more.size().y + 2.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width, height.max(96.0)), egui::Sense::hover());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        let w = widgets::text(&mut cv, title, rect.min.x, rect.min.y);
        cv.fill(evo_ui::cv::r(rect.min.x + w + 14.0, rect.min.y + 14.0, 6.0, 6.0), t.red);
        let below = rect.min.y + y_intro + intro.size().y + gap;
        widgets::text(&mut cv, intro, rect.min.x, rect.min.y + y_intro);
        widgets::text(&mut cv, more, rect.min.x, below);
        ui.painter().add(cv.finish());
    });
    for (group, label) in GROUPS {
        let mods: Vec<&'static Module> = MODULES.iter().filter(|m| m.group == Some(*group)).collect();
        if mods.is_empty() {
            continue;
        }
        widgets::panel(ui, false, |ui| {
            widgets::section(ui, label);
            let gap = 8.0;
            let columns = ((ui.available_width() + gap) / (232.0 + gap)).floor().max(1.0) as usize;
            let w = ((ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32).floor();
            for row in mods.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for m in row {
                        if card(ui, vec2(w, 92.0), m).clicked() {
                            *go = Some(m);
                        }
                    }
                });
            }
        });
    }
}

fn wrapped(ui: &Ui, text_: &str, font: &egui::FontId, c: evo_theme::C, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(text_.to_string(), egui::TextFormat::simple(font.clone(), col(c)));
    job.wrap = TextWrapping { max_width: width, max_rows: rows, break_anywhere: false, overflow_character: Some('…') };
    ui.painter().layout_job(job)
}

/// one module: its code in the accent, its name, and what it does in two lines
fn card(ui: &mut Ui, size: egui::Vec2, m: &'static Module) -> egui::Response {
    widgets::tile(ui, size, false, |cv, rect, ink, sk, ui| {
        let t = sk.look.theme;
        let g = label_galley(ui, sk, m.code, t.accent_text());
        widgets::text(cv, g, rect.min.x + 12.0, rect.min.y + 10.0);
        if m.auth {
            let g = galley(ui, "sign-in", &sk.faces.small, t.text_faint);
            widgets::text_right(cv, g, evo_ui::cv::r(rect.min.x, rect.min.y + 8.0, rect.width() - 12.0, 18.0));
        }
        let g = galley(ui, m.name, &sk.faces.body, ink);
        widgets::text(cv, g, rect.min.x + 12.0, rect.min.y + 30.0);
        let g = wrapped(ui, m.desc, &sk.faces.small, t.text_dim, rect.width() - 24.0, 2);
        widgets::text(cv, g, rect.min.x + 12.0, rect.min.y + 54.0);
    })
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// a module this build does not have yet: what it is, what was typed after its code, and where it lives meanwhile
pub fn module_page(ui: &mut Ui, m: &'static Module, arg: &str) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.spacing_mut().item_spacing.y = 12.0;
    widgets::panel(ui, true, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 76.0), egui::Sense::hover());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        let g = label_galley(ui, &sk, m.code, t.accent_text());
        let w = text(&mut cv, g, rect.min.x, rect.min.y);
        if let Some(group) = m.group {
            let g = galley(ui, group.label(), &sk.faces.small, t.text_faint);
            text(&mut cv, g, rect.min.x + w + 12.0, rect.min.y + 1.0);
        }
        let g = galley(ui, m.name, &sk.faces.head, t.text);
        text(&mut cv, g, rect.min.x, rect.min.y + 22.0);
        let g = galley(ui, m.desc, &sk.faces.body, t.text_dim);
        text(&mut cv, g, rect.min.x, rect.min.y + 54.0);
        ui.painter().add(cv.finish());
    });
    widgets::panel(ui, false, |ui| {
        widgets::section(ui, "status");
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
