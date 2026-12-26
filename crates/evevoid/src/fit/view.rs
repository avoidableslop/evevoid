//! The pieces of the fittings desk, drawn the way the rest of the app is: whole pixels, the colours and type of the style in force.

use egui::{Role, Sense, Ui, WidgetInfo, vec2};
use evo_theme::{C, Theme};
use evo_ui::Skin;
use evo_ui::cv::{Cv, col, r};
use evo_ui::widgets::{self, Head, galley, text_mid, text_right};

use super::model::{Bar, Layer, Line, Report, Tile, Tone, Weapon, WeaponCol, reach, times};
use crate::grid::Order;
use crate::grid::view::{Cell, Col, clip, table_of};

const ROW: f32 = 22.0;

/// what a press in the paste panel asks for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Nothing,
    Analyse,
    Example,
    Clear,
}

fn ink(t: &Theme, tone: Tone) -> C {
    match tone {
        Tone::Plain => t.text,
        Tone::Accent => t.legible(t.red),
        Tone::Good => t.legible(t.ok),
        Tone::Warn => t.warn,
        Tone::Bad => t.err,
    }
}

fn wash(t: &Theme, tone: Tone) -> Option<C> {
    match tone {
        Tone::Plain => None,
        Tone::Accent => Some(t.red),
        Tone::Good => Some(t.ok),
        Tone::Warn => Some(t.warn),
        Tone::Bad => Some(t.err),
    }
}

pub fn paste(ui: &mut Ui, id: egui::Id, text_: &mut String, note: &str, shown: bool) -> Press {
    widgets::head(ui, Head { n: Some(1), title: "paste a fit", note, ..Head::default() });
    ui.add_space(8.0);
    widgets::area(
        ui,
        id,
        text_,
        "paste a fit in EFT form\n\n[Rifter, my fit]\nDamage Control II\n...\n\n200mm AutoCannon II, Republic Fleet EMP S\n...\n\nHobgoblin II x3",
        if shown { 110.0 } else { 190.0 },
    );
    ui.add_space(8.0);
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let mut press = Press::Nothing;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if widgets::button(ui, "analyse", widgets::Tone::Primary, false, !text_.trim().is_empty()).clicked() {
            press = Press::Analyse;
        }
        if widgets::button(ui, "example", widgets::Tone::Plain, false, true).clicked() {
            press = Press::Example;
        }
        if widgets::button(ui, "clear", widgets::Tone::Ghost, false, !text_.is_empty()).clicked() {
            press = Press::Clear;
        }
        ui.label(
            egui::RichText::new("worked out on this machine with eve's own engine: nothing is sent anywhere, nothing is stored")
                .font(sk.faces.small.clone())
                .color(col(t.text_faint)),
        );
    });
    press
}

/// the hull and the fit: its name, what kind of ship, what it holds, and what the game's data did not know
pub fn identity(ui: &mut Ui, rep: &Report) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, true, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.add(egui::Label::new(egui::RichText::new(&rep.ship).font(sk.faces.value.clone()).color(col(t.text_hi))).wrap_mode(egui::TextWrapMode::Extend));
            widgets::chip(ui, &rep.class, t.red);
            ui.add(
                egui::Label::new(egui::RichText::new(format!("“{}”", rep.name)).font(sk.faces.body.clone()).color(col(t.text_dim)))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
        });
        ui.add_space(4.0);
        ui.label(egui::RichText::new(&rep.counts).font(sk.faces.small.clone()).color(col(t.text_faint)));
        if !rep.unknown.is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                ui.label(egui::RichText::new("not in the game's data, left out:").font(sk.faces.small.clone()).color(col(t.warn)));
                for u in rep.unknown.iter().take(8) {
                    widgets::chip(ui, &clip(u, 44), t.warn);
                }
                if rep.unknown.len() > 8 {
                    ui.label(egui::RichText::new(format!("and {} more", rep.unknown.len() - 8)).font(sk.faces.small.clone()).color(col(t.text_faint)));
                }
            });
        }
    });
}

pub fn tiles(ui: &mut Ui, tiles: &[Tile; 4]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let gap = 8.0;
    // four across, or two and two when the window is narrow
    let per = if ui.available_width() < 980.0 { 2 } else { 4 };
    let w = ((ui.available_width() - (per - 1) as f32 * gap) / per as f32).floor();
    // a line under a figure is cut at the width of its tile, at the widest face's advance
    let room = ((w - 24.0) / 8.0) as usize;
    ui.spacing_mut().item_spacing = vec2(gap, gap);
    for row in tiles.chunks(per) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for k in row {
                let resp = widgets::kpi(ui, vec2(w, 84.0), k.label, &k.value, &clip(&k.sub, room.max(12)), wash(&t, k.tone));
                resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{}: {}, {}", k.label, k.value, k.sub)));
            }
        });
    }
}

pub const WEAPONS: [Col<WeaponCol>; 7] = [
    Col { label: "weapon", end: 0.25, right: false, key: Some(WeaponCol::Name) },
    Col { label: "charge", end: 0.46, right: false, key: Some(WeaponCol::Charge) },
    Col { label: "n", end: 0.52, right: true, key: Some(WeaponCol::Count) },
    Col { label: "dps", end: 0.61, right: true, key: Some(WeaponCol::Dps) },
    Col { label: "volley", end: 0.71, right: true, key: Some(WeaponCol::Volley) },
    Col { label: "sustained", end: 0.83, right: true, key: Some(WeaponCol::Sustained) },
    Col { label: "reach", end: 1.0, right: true, key: Some(WeaponCol::Range) },
];

/// the weapons: what each does, and the total under them
pub fn weapons(ui: &mut Ui, rep: &Report, at: &[usize], order: Order<WeaponCol>) -> Option<WeaponCol> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let acc = t.legible(t.red);
    let mut pressed = None;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(2), title: "offence", count: Some(rep.weapons.len()), ..Head::default() });
        ui.add_space(4.0);
        if rep.weapons.is_empty() {
            note(ui, "nothing in this fit does damage: no turret, launcher, bomb, drone or fighter is loaded and running");
            return;
        }
        let p: &[Weapon] = &rep.weapons;
        let cell = |row: usize, c: usize| {
            let q = &p[at[row]];
            let (hi, lo) = if q.active { (t.text, t.text_dim) } else { (t.text_faint, t.text_faint) };
            match c {
                0 => Cell::new(clip(&q.name, 38), hi),
                1 => Cell::new(if q.charge.is_empty() { "-".to_string() } else { clip(&q.charge, 32) }, lo),
                2 => Cell::new(times(q), lo),
                3 => Cell::new(if q.active { super::model::big(q.dps) } else { "off".to_string() }, if q.active { acc } else { lo }),
                4 => Cell::new(super::model::big(q.volley), hi),
                5 => Cell::new(super::model::big(q.sustained), hi),
                _ => Cell::new(reach(q), lo),
            }
        };
        let tip = |row: usize| {
            let q = &p[at[row]];
            Some(format!("{}  ·  {} of them  ·  {}", q.name, q.count, if q.active { "running" } else { "switched off: not in the total" }))
        };
        pressed = table_of(ui, "weapons", &WEAPONS, order, p.len(), 300.0, &cell, &tip);
        note(ui, &rep.totals);
    });
    pressed
}

/// a spec-sheet row: the name of the figure at the left, the figure after it
fn kv(ui: &mut Ui, line: &Line) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{}: {}", line.label, line.value)));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let split = (rect.width() * 0.38).round();
    let g = galley(ui, line.label, &sk.faces.small, t.text_faint);
    text_mid(&mut cv, g, rect.min.x, rect);
    let room = ((rect.width() - split) / 6.6) as usize;
    let g = galley(ui, &clip(&line.value, room.max(8)), &sk.faces.body, ink(&t, line.tone));
    text_mid(&mut cv, g, rect.min.x + split, rect);
    cv.fill(r(rect.min.x, rect.max.y - 1.0, rect.width(), 1.0), t.border.lerp(t.bg, 0.6));
    ui.painter().add(cv.finish());
}

/// a titled panel of spec-sheet rows
pub fn lines(ui: &mut Ui, n: usize, title: &str, rows: &[Line]) {
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(n), title, ..Head::default() });
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        for l in rows {
            kv(ui, l);
        }
    });
}

/// what the hull has and what the fit asks of it: one bar for each, red when the fit asks for more
pub fn resources(ui: &mut Ui, n: usize, bars: &[Bar]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, false, |ui| {
        let over = super::model::over(bars);
        let note_ = if over.is_empty() { String::new() } else { format!("over: {}", over.join(", ")) };
        widgets::head(ui, Head { n: Some(n), title: "resources", note: &note_, ..Head::default() });
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        for b in bars {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
            resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{}: {}{}", b.label, b.text, if b.over { ", over" } else { "" })));
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
            let w = rect.width();
            let g = galley(ui, b.label, &sk.faces.small, t.text_faint);
            text_mid(&mut cv, g, rect.min.x, rect);
            let full = if b.total > 0.0 {
                (b.used / b.total) as f32
            } else if b.used > 0.0 {
                1.0
            } else {
                0.0
            };
            let c = if b.over {
                t.err
            } else if full > 0.9 {
                t.warn
            } else {
                t.legible(t.red)
            };
            let track = r(rect.min.x + (w * 0.30).round(), (rect.center().y - 4.0).round(), (w * 0.34).round(), 8.0);
            cv.gauge(track, 14, full, c, t.surface.lerp(t.border, 0.3), 2.0);
            let g = galley(ui, &b.text, &sk.faces.small, if b.over { t.err } else { t.text_dim });
            text_right(&mut cv, g, rect);
            ui.painter().add(cv.finish());
        }
    });
}

/// the hit points of each layer and what each turns away of each kind of damage, then what repairs it
pub fn defence(ui: &mut Ui, n: usize, layers: &[Layer], rows: &[Line]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    // the four kinds of damage, in the colours the game's own resist bars use
    let kinds: [(&str, C); 4] = [("em", C::hex(0x4ea5ff)), ("therm", C::hex(0xff8040)), ("kin", C::hex(0xb9c2cc)), ("expl", C::hex(0xffc94d))];
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(n), title: "defence", ..Head::default() });
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        // the header of the little table
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let cols = layer_cols(rect.width());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        let mut head_cell = |label: &str, x: f32, w: f32, right: bool, c: C| {
            let g = galley(ui, label, &sk.faces.small, c);
            let rr = r(rect.min.x + x, rect.min.y, w, ROW);
            if right {
                text_right(&mut cv, g, rr)
            } else {
                text_mid(&mut cv, g, rr.min.x, rr)
            };
        };
        head_cell("layer", 0.0, cols.name, false, t.text_faint);
        head_cell("hp", cols.name, cols.hp, true, t.text_faint);
        for (i, (k, c)) in kinds.iter().enumerate() {
            head_cell(k, cols.res0 + i as f32 * cols.res, cols.res - 10.0, false, t.legible(*c));
        }
        head_cell("ehp", rect.width() - cols.ehp, cols.ehp, true, t.text_faint);
        ui.painter().add(cv.finish());
        for l in layers {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            resp.widget_info(|| {
                let res: Vec<String> = kinds.iter().zip(l.resist).map(|((k, _), v)| format!("{k} {:.0}%", v * 100.0)).collect();
                WidgetInfo::labeled(Role::Label, true, format!("{}: {} hp, {}, {} effective", l.name, l.hp, res.join(", "), l.ehp))
            });
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
            let top = r(rect.min.x, rect.min.y, rect.width(), 22.0);
            let g = galley(ui, l.name, &sk.faces.body, t.text);
            text_mid(&mut cv, g, rect.min.x, top);
            let g = galley(ui, &l.hp, &sk.faces.body, t.text);
            text_right(&mut cv, g, r(rect.min.x + cols.name, top.min.y, cols.hp, 22.0));
            for (i, ((_, c), v)) in kinds.iter().zip(l.resist).enumerate() {
                let x = rect.min.x + cols.res0 + i as f32 * cols.res;
                let g = galley(ui, &format!("{:.0}%", v * 100.0), &sk.faces.small, t.text_dim);
                text_mid(&mut cv, g, x, r(x, top.min.y, cols.res, 14.0));
                cv.gauge(
                    r(x.round(), (rect.min.y + 18.0).round(), (cols.res - 10.0).round(), 4.0),
                    8,
                    v.clamp(0.0, 1.0),
                    t.legible(*c),
                    t.surface.lerp(t.border, 0.3),
                    1.0,
                );
            }
            let g = galley(ui, &l.ehp, &sk.faces.body, t.legible(t.ok));
            text_right(&mut cv, g, r(rect.max.x - cols.ehp, top.min.y, cols.ehp, 22.0));
            cv.fill(r(rect.min.x, rect.max.y - 1.0, rect.width(), 1.0), t.border.lerp(t.bg, 0.6));
            ui.painter().add(cv.finish());
        }
        ui.add_space(4.0);
        for l in rows {
            kv(ui, l);
        }
    });
}

/// where the columns of the layer table sit across `w` pixels
struct LayerCols {
    name: f32,
    hp: f32,
    res0: f32,
    res: f32,
    ehp: f32,
}

fn layer_cols(w: f32) -> LayerCols {
    let (name, hp, ehp) = (64.0, 70.0, 70.0);
    let res0 = name + hp + 12.0;
    let res = ((w - res0 - ehp - 8.0) / 4.0).floor().max(40.0);
    LayerCols { name, hp, res0, res, ehp }
}

/// what stands where the results will be: why there are none
pub fn empty(ui: &mut Ui, line: &str, bad: bool) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(2), title: "analysis", ..Head::default() });
        ui.add_space(10.0);
        ui.add(egui::Label::new(egui::RichText::new(line).font(sk.faces.body.clone()).color(col(if bad { t.warn } else { t.text_dim }))).wrap());
        ui.add_space(6.0);
    });
}

/// a line of small print under a table
pub fn note(ui: &mut Ui, s: &str) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new(s).font(sk.faces.small.clone()).color(col(t.text_faint))).wrap());
}
