//! The pieces of the route desk, drawn the way the rest of the app is: whole pixels, the colours and type of the style in force.

use egui::{Rect, Role, Sense, Ui, WidgetInfo, vec2};
use evo_route::jump::HULLS;
use evo_theme::{C, Theme};
use evo_ui::Skin;
use evo_ui::cv::{Cv, col, r};
use evo_ui::widgets::{self, Head, galley, spaced, text_mid, text_right};
use evo_war::{Band, sec_band, sec_color, sec_str};

use super::model::{Controls, EXAMPLES, GateRow, How, JumpRow, Said, Say, Tile, Tone, burn_per_ly, range_ly};
use crate::grid::view::clip;
use evo_core::format::to_fixed;

const ROW: f32 = 26.0;

/// what a press in the planner asks for
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    Nothing,
    /// plan it: the button, or Enter in a box
    Plot,
    /// a choice was made that changes the plan, and a plan is there to change
    Changed,
    Copy,
    Example(usize),
    /// a name offered under a box was picked
    Fill(Side, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    From,
    To,
}

fn wash(t: &Theme, tone: Tone) -> Option<C> {
    match tone {
        Tone::Plain => None,
        Tone::Good => Some(t.ok),
        Tone::Warn => Some(t.warn),
        Tone::Bad => Some(t.err),
    }
}

const LABELS: [&str; 8] = ["FROM", "TO", "VIA", "HOW", "SHIP", "SKILLS", "FUEL A LY", "TRY"];

/// what a box says about its name, beside it: the words, and the systems to pick when the start of a name means several
fn say(ui: &mut Ui, s: &Say, side: Option<Side>, press: &mut Press) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    if s.text.is_empty() {
        return;
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().clamp(80.0, 560.0), 28.0), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, s.text.clone()));
    if ui.is_rect_visible(rect) {
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        let room = (rect.width() / 6.4) as usize;
        let g = galley(ui, &clip(&s.text, room.max(12)), &sk.faces.small, if s.bad { t.warn } else { t.text_dim });
        text_mid(&mut cv, g, rect.min.x + 10.0, rect);
        ui.painter().add(cv.finish());
    }
    if let (Some(side), true) = (side, !s.pick.is_empty()) {
        for name in &s.pick {
            if widgets::chip_button(ui, name).clicked() {
                *press = Press::Fill(side, name.clone());
            }
        }
    }
}

/// the planner: where from and to, by which way, and for a jump chain the ship and its skills
pub fn planner(ui: &mut Ui, c: &mut Controls, said: &Said, plotted: bool, copyable: bool) -> Press {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let mut press = Press::Nothing;
    widgets::panel(ui, true, |ui| {
        widgets::head(ui, Head { n: Some(1), title: "plan", ..Head::default() });
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let lw = LABELS.iter().map(|l| spaced(ui, l, &sk.faces.micro, t.text_faint, 1.6).size().x).fold(0.0, f32::max).ceil() + 16.0;
        let mut enter = false;
        for (label, id, hint, width, side) in
            [("FROM", "route-from", "a system: Jita, Jit or 30000142", 240.0, Some(Side::From)), ("TO", "route-to", "a system: Amarr", 240.0, Some(Side::To))]
        {
            ui.horizontal(|ui| {
                widgets::caption(ui, label, lw);
                let text_ = if side == Some(Side::From) { &mut c.from } else { &mut c.to };
                let resp = widgets::field(ui, egui::Id::unique(id), text_, hint, width);
                enter |= resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                say(ui, if side == Some(Side::From) { &said.from } else { &said.to }, side, &mut press);
            });
        }
        if c.how != How::Jump {
            ui.horizontal(|ui| {
                widgets::caption(ui, "VIA", lw);
                let resp = widgets::field(ui, egui::Id::unique("route-via"), &mut c.via, "up to three stops, parted by commas", 320.0);
                enter |= resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                say(ui, &said.via, None, &mut press);
            });
        }
        ui.horizontal(|ui| {
            widgets::caption(ui, "HOW", lw);
            for how in How::ALL {
                if widgets::button(ui, how.word(), widgets::Tone::Ghost, c.how == how, true).clicked() && c.how != how {
                    c.how = how;
                    if plotted {
                        press = Press::Changed;
                    }
                }
            }
        });
        if c.how == How::Jump {
            ui.horizontal_wrapped(|ui| {
                widgets::caption(ui, "SHIP", lw);
                for (i, h) in HULLS.iter().enumerate() {
                    if widgets::button(ui, h.name, widgets::Tone::Ghost, c.hull == i, true).clicked() && c.hull != i {
                        c.pick_hull(i);
                        if plotted {
                            press = Press::Changed;
                        }
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                widgets::caption(ui, "SKILLS", lw);
                level(ui, "jump drive calibration", &mut c.jdc, plotted, &mut press);
                ui.add_space(14.0);
                level(ui, "jump fuel conservation", &mut c.jfc, plotted, &mut press);
            });
            ui.horizontal(|ui| {
                widgets::caption(ui, "FUEL A LY", lw);
                let resp = widgets::field(ui, egui::Id::unique("route-iso"), &mut c.iso_text, "isotopes", 96.0);
                if resp.changed() {
                    c.typed_iso();
                    if plotted {
                        press = Press::Changed;
                    }
                }
                if resp.lost_focus() {
                    c.iso_text = super::model::trim_number(c.iso);
                }
                enter |= resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let info = format!(
                    "range {} ly · {} isotopes a light-year after the skill",
                    to_fixed(range_ly(c.hull, c.jdc), 1),
                    to_fixed(burn_per_ly(c.hull, c.iso, c.jfc), 0)
                );
                let g = galley(ui, &info, &sk.faces.small, t.text_dim);
                let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 12.0, 26.0), Sense::hover());
                let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
                text_mid(&mut cv, g, rect.min.x + 8.0, rect);
                ui.painter().add(cv.finish());
            });
            ui.horizontal(|ui| {
                ui.add_space(lw + 6.0);
                if widgets::toggle(ui, &mut c.avoid_hs, "keep the stops out of high security", "a jump drive cannot start in high security").changed()
                    && plotted
                {
                    press = Press::Changed;
                }
            });
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add_space(lw + 6.0);
            let ready = !c.from.trim().is_empty() && !c.to.trim().is_empty();
            if widgets::button(ui, if c.how == How::Jump { "plot the jumps" } else { "plot the route" }, widgets::Tone::Primary, false, ready).clicked() {
                press = Press::Plot;
            }
            if widgets::button(ui, "copy the stops", widgets::Tone::Ghost, false, copyable).clicked() {
                press = Press::Copy;
            }
        });
        ui.horizontal_wrapped(|ui| {
            widgets::caption(ui, "TRY", lw);
            for (i, e) in EXAMPLES.iter().enumerate() {
                if widgets::chip_button(ui, e.label).clicked() {
                    press = Press::Example(i);
                }
            }
        });
        if enter && press == Press::Nothing {
            press = Press::Plot;
        }
    });
    press
}

/// a skill level 0 to 5, as a row of cells with its name before it
fn level(ui: &mut Ui, name: &str, v: &mut u8, plotted: bool, press: &mut Press) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let g = galley(ui, name, &sk.faces.small, t.text_dim);
    let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 10.0, 24.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    text_mid(&mut cv, g, rect.min.x, rect);
    ui.painter().add(cv.finish());
    for n in 0..=5u8 {
        if widgets::cell(ui, &n.to_string(), *v == n, 28.0).clicked() && *v != n {
            *v = n;
            if plotted {
                *press = Press::Changed;
            }
        }
    }
}

pub fn tiles(ui: &mut Ui, tiles: &[Tile; 4]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let gap = 8.0;
    let per = if ui.available_width() < 980.0 { 2 } else { 4 };
    let w = ((ui.available_width() - (per - 1) as f32 * gap) / per as f32).floor();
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

/// the rail the stops hang on: a line down the left, and a square on it for each stop in the colour of its security
fn rail(cv: &mut Cv, t: &Theme, rect: Rect, x: f32, (first, last): (bool, bool), dot: C, big: bool) {
    let line = t.border.lerp(t.text_faint, 0.45);
    let cy = (rect.center().y).round();
    let top = if first { cy } else { rect.min.y };
    let bottom = if last { cy } else { rect.max.y };
    cv.fill(r(x - 1.0, top, 2.0, bottom - top), line);
    let d = if big { 12.0 } else { 8.0 };
    cv.fill(r(x - d / 2.0, cy - d / 2.0, d, d), dot);
    if big {
        cv.outline(r(x - d / 2.0 - 2.0, cy - d / 2.0 - 2.0, d + 4.0, d + 4.0), t.text_hi.alpha(0.55), 1.0);
    }
}

fn sec_ink(t: &Theme, sec: f64) -> C {
    t.legible(C::hex(sec_color(sec)))
}

fn band_word(sec: f64) -> &'static str {
    match sec_band(sec) {
        Band::High => "high",
        Band::Low => "low",
        Band::Null => "null",
    }
}

/// the header of the rows: spaced small capitals over the columns
fn heads(ui: &mut Ui, cols: &[(&str, f32, f32, bool)]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    for (label, x, w, right) in cols {
        let g = spaced(ui, label, &sk.faces.micro, t.text_faint, 1.6);
        let cell = r(rect.min.x + x, rect.min.y, *w, rect.height());
        if *right {
            text_right(&mut cv, g, cell)
        } else {
            text_mid(&mut cv, g, cell.min.x, cell)
        };
    }
    cv.fill(r(rect.min.x, rect.max.y - 1.0, rect.width(), 1.0), t.border.lerp(t.bg, 0.45));
    ui.painter().add(cv.finish());
}

/// where the columns of a gate path sit across `w` pixels: the system from 64, the region after it, and the security and its class at the
/// right
struct GateCols {
    region: f32,
    /// the right edge of the security figure
    sec: f32,
    class: f32,
    show_region: bool,
}

fn gate_cols(w: f32) -> GateCols {
    GateCols { region: 340.0, sec: w - 88.0, class: w - 72.0, show_region: w >= 720.0 }
}

/// the stops of a gate path, each on the rail
pub fn gate_rows(ui: &mut Ui, rows: &[GateRow]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.spacing_mut().item_spacing.y = 0.0;
    let gc = gate_cols(ui.available_width());
    let mut cols = vec![("STOP", 64.0, 200.0, false), ("SEC", gc.sec - 60.0, 60.0, true), ("CLASS", gc.class, 64.0, false)];
    if gc.show_region {
        cols.insert(1, ("REGION", gc.region, 200.0, false));
    }
    heads(ui, &cols);
    for (i, row) in rows.iter().enumerate() {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        resp.widget_info(|| {
            WidgetInfo::labeled(
                Role::Label,
                true,
                format!("stop {}: {}, {} {} security, {}", row.n, row.name, sec_str(row.sec), band_word(row.sec), row.region),
            )
        });
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let (first, last) = (i == 0, i + 1 == rows.len());
        let big = first || last;
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        let exposed = super::model::exposed(row.sec);
        if exposed {
            cv.wash_h(rect, t.err.alpha(0.07), t.err.alpha(0.0));
        }
        let g = galley(ui, &row.n.to_string(), &sk.faces.small, t.text_faint);
        text_right(&mut cv, g, r(rect.min.x, rect.min.y, 28.0, ROW));
        rail(&mut cv, &t, rect, rect.min.x + 44.0, (first, last), C::hex(sec_color(row.sec)), big);
        let g = galley(ui, &row.name, &sk.faces.body, if big { t.text_hi } else { t.text });
        let w = text_mid(&mut cv, g, rect.min.x + 64.0, rect);
        if row.via {
            let g = spaced(ui, "VIA", &sk.faces.micro, t.legible(t.red), 1.6);
            text_mid(&mut cv, g, rect.min.x + 64.0 + w + 10.0, rect);
        }
        if gc.show_region {
            let g = galley(ui, &clip(&row.region, 26), &sk.faces.small, t.text_dim);
            text_mid(&mut cv, g, rect.min.x + gc.region, rect);
        }
        let g = galley(ui, &sec_str(row.sec), &sk.faces.body, sec_ink(&t, row.sec));
        text_right(&mut cv, g, r(rect.min.x + gc.sec - 60.0, rect.min.y, 60.0, ROW));
        let g = galley(ui, band_word(row.sec), &sk.faces.small, if exposed { t.warn } else { t.text_faint });
        text_mid(&mut cv, g, rect.min.x + gc.class, rect);
        cv.fill(r(rect.min.x + 64.0, rect.max.y - 1.0, rect.width() - 64.0, 1.0), t.border.lerp(t.bg, 0.75));
        ui.painter().add(cv.finish());
    }
}

/// where the columns of a jump chain sit, counted from the right edge of `w` pixels
struct JumpCols {
    ly: f32,
    iso: f32,
    fatigue: f32,
    cooldown: f32,
    sec: f32,
    region: f32,
    show_region: bool,
    /// the wait after a jump: left out where the other figures need the room
    show_cooldown: bool,
}

fn jump_cols(w: f32) -> JumpCols {
    if w < 760.0 {
        // narrow: the figures close up from the right edge and the cooldown goes
        let (fatigue, iso, ly, sec) = (w - 104.0, w - 180.0, w - 246.0, w - 278.0);
        return JumpCols { ly, iso, fatigue, cooldown: w, sec, region: sec - 170.0, show_region: false, show_cooldown: false };
    }
    let cooldown = w - 84.0;
    let fatigue = cooldown - 118.0;
    let iso = fatigue - 108.0;
    let ly = iso - 84.0;
    let sec = ly - 52.0;
    JumpCols { ly, iso, fatigue, cooldown, sec, region: sec - 170.0, show_region: w >= 860.0, show_cooldown: true }
}

/// the jumps of a chain, each on the rail, with what it costs
pub fn jump_rows(ui: &mut Ui, rows: &[JumpRow]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.spacing_mut().item_spacing.y = 0.0;
    let jc = jump_cols(ui.available_width());
    let mut cols = vec![
        ("FROM TO", 64.0, 260.0, false),
        ("SEC", jc.sec, 44.0, true),
        ("LY", jc.ly, 76.0, true),
        ("ISOTOPES", jc.iso, 100.0, true),
        ("FATIGUE", jc.fatigue, 100.0, true),
    ];
    if jc.show_cooldown {
        cols.push(("COOLDOWN", jc.cooldown, 84.0, true));
    }
    if jc.show_region {
        cols.insert(1, ("REGION", jc.region, 160.0, false));
    }
    heads(ui, &cols);
    for (i, row) in rows.iter().enumerate() {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        resp.widget_info(|| {
            WidgetInfo::labeled(
                Role::Label,
                true,
                format!(
                    "jump {}: {} to {}, {} light-years, {} isotopes, fatigue {}, cooldown {}",
                    row.n, row.from, row.to, row.ly, row.isotopes, row.fatigue, row.cooldown
                ),
            )
        });
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let last = i + 1 == rows.len();
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        if super::model::exposed(row.sec) {
            cv.wash_h(rect, t.err.alpha(0.05), t.err.alpha(0.0));
        }
        let g = galley(ui, &row.n.to_string(), &sk.faces.small, t.text_faint);
        text_right(&mut cv, g, r(rect.min.x, rect.min.y, 28.0, ROW));
        rail(&mut cv, &t, rect, rect.min.x + 44.0, (i == 0, last), C::hex(sec_color(row.sec)), last);
        // the jump is from one name to the next
        let from_room = (jc.region.max(jc.sec - 40.0) - 64.0).max(100.0);
        let g = galley(ui, &clip(&row.from, 18), &sk.faces.small, t.text_dim);
        let w = widgets::text_mid(&mut cv, g, rect.min.x + 64.0, rect);
        let g = galley(ui, "to", &sk.faces.small, t.text_faint);
        let w2 = widgets::text_mid(&mut cv, g, rect.min.x + 64.0 + w + 8.0, rect);
        let to_x = rect.min.x + 64.0 + w + 8.0 + w2 + 8.0;
        let g = galley(ui, &clip(&row.to, (((from_room - w - w2 - 16.0) / 7.6) as usize).clamp(6, 22)), &sk.faces.body, if last { t.text_hi } else { t.text });
        widgets::text_mid(&mut cv, g, to_x, rect);
        if jc.show_region {
            let g = galley(ui, &clip(&row.region, 22), &sk.faces.small, t.text_dim);
            widgets::text_mid(&mut cv, g, rect.min.x + jc.region, rect);
        }
        let cell = |x: f32, w: f32| r(rect.min.x + x, rect.min.y, w, ROW);
        let g = galley(ui, &sec_str(row.sec), &sk.faces.body, sec_ink(&t, row.sec));
        text_right(&mut cv, g, cell(jc.sec, 44.0));
        let g = galley(ui, &row.ly, &sk.faces.body, t.text);
        text_right(&mut cv, g, cell(jc.ly, 76.0));
        let g = galley(ui, &row.isotopes, &sk.faces.body, t.text);
        text_right(&mut cv, g, cell(jc.iso, 100.0));
        let hot = match super::model::fatigue_tone(row.fatigue_min) {
            super::model::Tone::Bad => t.err,
            super::model::Tone::Warn => t.warn,
            _ => t.text,
        };
        let g = galley(ui, &row.fatigue, &sk.faces.body, hot);
        text_right(&mut cv, g, cell(jc.fatigue, 100.0));
        if jc.show_cooldown {
            let g = galley(ui, &row.cooldown, &sk.faces.small, t.text_dim);
            text_right(&mut cv, g, cell(jc.cooldown, 84.0));
        }
        cv.fill(r(rect.min.x + 64.0, rect.max.y - 1.0, rect.width() - 64.0, 1.0), t.border.lerp(t.bg, 0.75));
        ui.painter().add(cv.finish());
    }
}

/// the security along the way, a cell for each stop in the colour of its security: the low and null stretches show at a glance
pub fn ribbon(ui: &mut Ui, rows: &[GateRow]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    let low = rows.iter().filter(|r| super::model::exposed(r.sec)).count();
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("security along the way: {low} of {} stops in low or null", rows.len())));
    if !ui.is_rect_visible(rect) || rows.is_empty() {
        return;
    }
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let inner = r(rect.min.x + 44.0, rect.min.y + 4.0, rect.width() - 44.0 - 8.0, 12.0);
    let n = rows.len() as f32;
    let gap = if inner.width() / n >= 6.0 { 2.0 } else { 1.0 };
    let w = ((inner.width() - gap * (n - 1.0)) / n).floor().max(1.0);
    for (i, row) in rows.iter().enumerate() {
        let x = (inner.min.x + i as f32 * (w + gap)).round();
        cv.fill(r(x, inner.min.y, w, inner.height()), C::hex(sec_color(row.sec)));
    }
    let g = galley(ui, &rows[0].name, &sk.faces.small, t.text_dim);
    text_mid(&mut cv, g, inner.min.x, r(inner.min.x, rect.min.y + 18.0, 300.0, 16.0));
    let g = galley(ui, &rows[rows.len() - 1].name, &sk.faces.small, t.text_dim);
    text_right(&mut cv, g, r(inner.max.x - 300.0, rect.min.y + 18.0, 300.0, 16.0));
    ui.painter().add(cv.finish());
}

/// a panel of the page: its title and note, and what it holds
pub fn itinerary(ui: &mut Ui, n: usize, title: &str, note: &str, warnings: &[String], add: impl FnOnce(&mut Ui)) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(n), title, note, ..Head::default() });
        ui.add_space(4.0);
        for w in warnings {
            ui.add(egui::Label::new(egui::RichText::new(format!("! {w}")).font(sk.faces.small.clone()).color(col(t.warn))).wrap());
        }
        add(ui);
    });
}

/// what stands where the plan will be: why there is none
pub fn empty(ui: &mut Ui, line: &str, bad: bool) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(2), title: "itinerary", ..Head::default() });
        ui.add_space(10.0);
        ui.add(egui::Label::new(egui::RichText::new(line).font(sk.faces.body.clone()).color(col(if bad { t.warn } else { t.text_dim }))).wrap());
        ui.add_space(6.0);
    });
}
