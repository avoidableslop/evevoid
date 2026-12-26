//! The pieces of the industry desk, drawn the way the rest of the app is: whole pixels, the colours and type of the style in force.

use egui::{Rect, Response, Sense, Ui, vec2};
use evo_core::format::{dur_long, isk, isk_full, num, pct};
use evo_industry::{Job, PriceSide, Sec, Structure};
use evo_sde::industry::{Activity, Rig};
use evo_sde::{Sde, Type};
use evo_theme::C;
use evo_ui::Skin;
use evo_ui::cv::{Cv, r};
use evo_ui::widgets::{self, galley, label_galley, spaced, text, text_center, text_mid, text_right};

use super::model::{Controls, Row, trim as trim_num};

const ROW: f32 = 22.0;

fn some(x: f64) -> Option<f64> {
    Some(x)
}

/// an isk amount at the size of the room: to the cent while it is small, compact once it is big
fn money(x: f64) -> String {
    if x.abs() >= 1e7 { isk(some(x), 2) } else { isk_full(some(x)) }
}

/// an isk amount for a tile: always compact, as the web's tiles are
fn short_isk(x: f64) -> String {
    isk(some(x), 2)
}

fn units_of(n: f64) -> String {
    format!("{} unit{}", num(some(n)), if n == 1.0 { "" } else { "s" })
}

fn put(ui: &Ui, cv: &mut Cv, s: &str, font: &egui::FontId, c: C, x: f32, y: f32) -> f32 {
    text(cv, galley(ui, s, font, c), x, y)
}

fn put_right(ui: &Ui, cv: &mut Cv, s: &str, font: &egui::FontId, c: C, rect: Rect) {
    text_right(cv, galley(ui, s, font, c), rect);
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

/// what the feed says about the books and prices this page reads: how many are in, how old, and any trouble
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub books_in: usize,
    pub books_total: usize,
    /// when the oldest book was asked for
    pub fetched: Option<u64>,
    pub prices_fetched: Option<u64>,
    pub error: Option<String>,
    pub quiet_until: Option<u64>,
}

/// what makes the product
#[derive(Clone, Copy, Debug)]
pub struct Made {
    pub activity: Activity,
    pub blueprint: u32,
    pub per_run: u32,
}

/// how loud the status line is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Faint,
    Warn,
    Bad,
}

/// the words of the status line, and how loud they are
pub fn status_line(status: &Status, now: u64) -> (String, Tone) {
    match status {
        Status { quiet_until: Some(q), .. } if *q > now => (format!("ESI asked for quiet  ·  {} left", dur_long((*q - now) as f64)), Tone::Warn),
        Status { error: Some(e), books_in: 0, .. } => (clip(e, 80), Tone::Bad),
        Status { books_in, books_total, .. } if books_in < books_total => (format!("asking ESI…  {books_in} of {books_total} books in"), Tone::Faint),
        Status { fetched: Some(f), prices_fetched, error, .. } => {
            let mut s = format!("books {} old", dur_long(now.saturating_sub(*f) as f64));
            if let Some(p) = prices_fetched {
                s.push_str(&format!("  ·  prices {} old", dur_long(now.saturating_sub(*p) as f64)));
            }
            if error.is_some() {
                s.push_str("  ·  last refresh failed");
            }
            (s, if error.is_some() { Tone::Warn } else { Tone::Faint })
        }
        _ => ("asking ESI…".to_string(), Tone::Faint),
    }
}

/// the product, what makes it, and how fresh what the page read is
pub fn header(ui: &mut Ui, ty: &Type, sde: &Sde, made: Made, status: &Status, now: u64) {
    let Made { activity, blueprint, per_run } = made;
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 76.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let g = spaced(ui, "IND", &sk.faces.micro, t.accent_text(), 2.0);
    let w = text(&mut cv, g, rect.min.x, rect.min.y + 2.0);
    cv.fill(r(rect.min.x + w + 8.0, rect.min.y + 2.0, 1.0, 12.0), t.border.lerp(t.text_faint, 0.4));
    let what = if activity == Activity::Reaction { "reaction" } else { "manufacturing" };
    let g = spaced(ui, what, &sk.faces.micro, t.text_dim, 1.6);
    let w2 = text(&mut cv, g, rect.min.x + w + 18.0, rect.min.y + 2.0);
    let path = sde.group_path(ty.market_group).join("  ›  ");
    if !path.is_empty() {
        let g = spaced(ui, &format!("·  {path}"), &sk.faces.micro, t.text_faint, 1.2);
        text(&mut cv, g, rect.min.x + w + 18.0 + w2 + 10.0, rect.min.y + 2.0);
    }
    put(ui, &mut cv, ty.name, &sk.faces.head, t.text, rect.min.x, rect.min.y + 22.0);
    let makes = if per_run == 1 { "makes 1".to_string() } else { format!("makes {} a run", num(some(f64::from(per_run)))) };
    put(
        ui,
        &mut cv,
        &format!("#{}  ·  blueprint #{blueprint}  ·  {makes}  ·  priced at Jita 4-4", ty.id),
        &sk.faces.body,
        t.text_dim,
        rect.min.x,
        rect.min.y + 54.0,
    );
    let (line, tone) = status_line(status, now);
    let c = match tone {
        Tone::Faint => t.text_faint,
        Tone::Warn => t.warn,
        Tone::Bad => t.err,
    };
    put_right(ui, &mut cv, &line, &sk.faces.small, c, r(rect.min.x, rect.min.y, rect.width(), 18.0));
    ui.painter().add(cv.finish());
}

/// a small spaced label that sits in front of a row of controls, in a column as wide as the widest of them
fn label(ui: &mut Ui, s: &str, width: f32) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let g = spaced(ui, s, &sk.faces.micro, t.text_faint, 1.6);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    text_mid(&mut cv, g, rect.min.x, rect);
    ui.painter().add(cv.finish());
}

/// the labels of the controls panel: the column they sit in is as wide as the widest in the style in force
const LABELS: [&str; 8] = ["RUNS", "BLUEPRINT ME", "BLUEPRINT TE", "FACILITY", "RIG  ·  XL-SET", "SECURITY", "SYSTEM", "PRICED OFF"];

/// a compact choice: a cell with a word in it, lit when it is the one chosen
pub fn cell(ui: &mut Ui, s: &str, on: bool, min_w: f32) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let g = galley(ui, s, &sk.faces.small, if on { t.text_hi } else { t.text_dim });
    let (rect, resp) = ui.allocate_exact_size(vec2((g.size().x + 16.0).max(min_w), 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, s));
    if ui.is_rect_visible(rect) {
        let hov = resp.hovered();
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        if on {
            cv.wash_v(rect, t.red.alpha(0.30), t.red.alpha(0.12));
        } else if hov {
            cv.fill(rect, t.red.alpha(0.07));
        }
        cv.outline(
            rect,
            if on {
                t.red
            } else if hov {
                t.red.alpha(0.6)
            } else {
                t.border.lerp(t.text_faint, 0.25)
            },
            1.0,
        );
        text_center(&mut cv, g, rect);
        ui.painter().add(cv.finish());
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// everything the controls panel needs to know that is not a control
pub struct Know<'a> {
    pub activity: Activity,
    pub structures: Vec<&'static Structure>,
    pub rigs: Vec<&'a Rig>,
    /// the system the typed name resolves to: its name and true security, and where that puts it
    pub system: Option<(&'a str, Option<f64>)>,
    /// the cost index in force and where it came from
    pub index: f64,
    pub index_note: String,
    pub cheapest: Vec<(String, f64)>,
    pub max_runs: u32,
}

/// what the person changed on the controls panel
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changed {
    pub any: bool,
    /// a system chip was pressed: its name
    pub system: Option<String>,
}

/// the controls: runs, efficiency, facility, rig, where it stands, the system, which side of the book prices it
pub fn controls(ui: &mut Ui, c: &mut Controls, runs_text: &mut String, k: &Know<'_>) -> Changed {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let mut out = Changed::default();
    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
    let lw = LABELS.iter().map(|l| spaced(ui, l, &sk.faces.micro, t.text_faint, 1.6).size().x).fold(0.0, f32::max).ceil() + 16.0;
    // runs
    ui.horizontal(|ui| {
        label(ui, "RUNS", lw);
        let resp = widgets::field(ui, egui::Id::unique("ind-runs"), runs_text, "runs", 96.0);
        if resp.changed() {
            runs_text.retain(|ch| ch.is_ascii_digit());
            if let Ok(n) = runs_text.parse::<u32>() {
                c.runs = n.clamp(1, 1_000_000);
                out.any = true;
            }
        }
        if resp.lost_focus() {
            *runs_text = c.runs.to_string();
        }
        let tail = if c.runs > k.max_runs {
            format!("over the blueprint's {} runs a job: one job is priced as if it were allowed", num(some(f64::from(k.max_runs))))
        } else {
            format!("a job may run {} at most", num(some(f64::from(k.max_runs))))
        };
        let g = galley(ui, &tail, &sk.faces.small, if c.runs > k.max_runs { t.warn } else { t.text_faint });
        let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 26.0), Sense::hover());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        text_mid(&mut cv, g, rect.min.x + 8.0, rect);
        ui.painter().add(cv.finish());
    });
    if k.activity == Activity::Manufacturing {
        ui.horizontal(|ui| {
            label(ui, "BLUEPRINT ME", lw);
            for me in 0..=10u8 {
                if cell(ui, &me.to_string(), c.me == me, 30.0).clicked() {
                    c.me = me;
                    out.any = true;
                }
            }
        });
        ui.horizontal(|ui| {
            label(ui, "BLUEPRINT TE", lw);
            for te in (0..=20u8).step_by(2) {
                if cell(ui, &te.to_string(), c.te == te, 30.0).clicked() {
                    c.te = te;
                    out.any = true;
                }
            }
        });
    }
    ui.horizontal(|ui| {
        label(ui, "FACILITY", lw);
        for s in &k.structures {
            if widgets::button(ui, s.name, widgets::Tone::Ghost, c.structure == s.id, true).clicked() {
                c.structure = s.id;
                out.any = true;
            }
        }
    });
    let s = c.facility();
    let has_set = s.set != "-";
    if has_set {
        ui.horizontal_top(|ui| {
            label(ui, &format!("RIG  ·  {}-SET", s.set), lw);
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if cell(ui, "none", c.rig.is_none(), 48.0).clicked() {
                        c.rig = None;
                        out.any = true;
                    }
                    for rig in &k.rigs {
                        let short = rig.name.trim_start_matches("Standup ").trim_start_matches(&format!("{}-Set ", s.set));
                        let mark = format!("{short}  ·  -{}% ", trim_num(rig.material_bonus.max(rig.time_bonus)));
                        let resp = cell(ui, &mark, c.rig == Some(rig.type_id), 48.0);
                        let what = format!(
                            "{}: materials -{}%, time -{}% (before where it stands scales them)",
                            rig.name,
                            trim_num(rig.material_bonus),
                            trim_num(rig.time_bonus)
                        );
                        if resp.on_hover_text(what).clicked() {
                            c.rig = Some(rig.type_id);
                            out.any = true;
                        }
                    }
                    if k.rigs.is_empty() {
                        let g = galley(ui, "no rig of this set reaches this product", &sk.faces.small, t.text_faint);
                        let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 24.0), Sense::hover());
                        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
                        text_mid(&mut cv, g, rect.min.x + 8.0, rect);
                        ui.painter().add(cv.finish());
                    }
                });
            });
        });
    }
    ui.horizontal(|ui| {
        label(ui, "SECURITY", lw);
        for sec in Sec::ALL {
            let name = match sec {
                Sec::High => "High-sec",
                Sec::Low => "Low-sec",
                Sec::Null => "Null-sec",
            };
            if widgets::button(ui, name, widgets::Tone::Ghost, c.sec == sec, true).clicked() {
                c.sec = sec;
                out.any = true;
            }
        }
    });
    ui.horizontal_top(|ui| {
        label(ui, "SYSTEM", lw);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let resp = widgets::field(ui, egui::Id::unique("ind-system"), &mut c.system, "system name", 220.0);
                if resp.changed() {
                    out.any = true;
                }
                let line = match k.system {
                    Some((name, sec)) => {
                        format!("{name}{}  ·  index {:.2}%  ·  {}", sec.map_or(String::new(), |s| format!("  {s:.2}")), k.index * 100.0, k.index_note)
                    }
                    None => format!("no system called that  ·  index {:.2}%  ·  {}", k.index * 100.0, k.index_note),
                };
                let g = galley(ui, &line, &sk.faces.small, if k.system.is_some() { t.text_dim } else { t.warn });
                let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 28.0), Sense::hover());
                let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
                text_mid(&mut cv, g, rect.min.x + 8.0, rect);
                ui.painter().add(cv.finish());
            });
            if !k.cheapest.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    let g = galley(ui, "cheapest now", &sk.faces.small, t.text_faint);
                    let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 24.0), Sense::hover());
                    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
                    text_mid(&mut cv, g, rect.min.x, rect);
                    ui.painter().add(cv.finish());
                    for (name, idx) in &k.cheapest {
                        if widgets::chip_button(ui, &format!("{name}  {:.2}%", idx * 100.0)).clicked() {
                            out.system = Some(name.clone());
                            out.any = true;
                        }
                    }
                });
            }
        });
    });
    ui.horizontal(|ui| {
        label(ui, "PRICED OFF", lw);
        for (side, name) in [(PriceSide::Buy, "the bids"), (PriceSide::Sell, "the asks")] {
            if widgets::button(ui, name, widgets::Tone::Ghost, c.side == side, true).clicked() {
                c.side = side;
                out.any = true;
            }
        }
        let hint = match c.side {
            PriceSide::Buy => "materials as placed bids, the product dumped into the bids",
            PriceSide::Sell => "materials taken from the asks, the product listed as an ask",
        };
        let g = galley(ui, hint, &sk.faces.small, t.text_faint);
        let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 28.0), Sense::hover());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        text_mid(&mut cv, g, rect.min.x + 8.0, rect);
        ui.painter().add(cv.finish());
    });
    out
}

/// what the job comes to, in six tiles
pub struct Tiles<'a> {
    pub job: &'a Job,
    pub complete: bool,
    pub waiting: usize,
    pub unpriced: usize,
    pub lines: usize,
    pub depth_isk: f64,
    pub activity: Activity,
    pub me: u8,
    pub te: u8,
    pub facility: &'a str,
    pub side: PriceSide,
}

pub fn kpis(ui: &mut Ui, k: &Tiles<'_>) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (good, bad) = (t.legible(t.ok), t.legible(t.err));
    let j = k.job;
    let why = if k.waiting > 0 {
        format!("waiting for {} book{}", k.waiting, if k.waiting == 1 { "" } else { "s" })
    } else if k.unpriced > 0 {
        format!("{} material{} with no price", k.unpriced, if k.unpriced == 1 { "" } else { "s" })
    } else {
        "waiting for ESI's prices".to_string()
    };
    let have_materials = k.waiting == 0 && k.lines > 0;
    let depth =
        if k.depth_isk >= j.material_cost * 0.0005 && k.depth_isk > 0.0 { format!("  ·  +{} depth", isk(some(k.depth_isk), 2)) } else { String::new() };
    let items: Vec<(&str, String, String, Option<C>)> = vec![
        (
            "materials",
            if have_materials { short_isk(j.material_cost) } else { "—".into() },
            if have_materials { format!("{} lines{depth}", k.lines) } else { why.clone() },
            Some(t.warn),
        ),
        (
            "job cost",
            j.install.map_or("—".into(), |c| short_isk(c.total_job_cost)),
            j.install.map_or_else(|| "needs ESI's adjusted prices".to_string(), |c| format!("eiv {}", isk(some(c.eiv), 2))),
            Some(t.warn),
        ),
        (
            "revenue",
            if k.complete { short_isk(j.revenue) } else { "—".into() },
            if k.complete { format!("{}  ·  after tax{}", units_of(j.output), if k.side == PriceSide::Sell { " + broker" } else { "" }) } else { why.clone() },
            Some(good),
        ),
        (
            "profit",
            if k.complete { short_isk(j.profit) } else { "—".into() },
            if k.complete { format!("{} margin", pct(some(j.profit / j.cost.max(1.0)), 1)) } else { why.clone() },
            k.complete.then_some(if j.profit >= 0.0 { good } else { bad }),
        ),
        (
            "isk / hour",
            j.per_hour.map_or("—".into(), short_isk),
            if k.complete { "per slot".to_string() } else { why },
            j.per_hour.map(|p| if p >= 0.0 { good } else { bad }),
        ),
        (
            "time",
            if j.time_seconds > 0.0 { dur_long(j.time_seconds) } else { "—".into() },
            if k.activity == Activity::Reaction { k.facility.to_string() } else { format!("TE {}  ·  {}", k.te, k.facility) },
            None,
        ),
    ];
    let _ = k.me;
    let per_row = if ui.available_width() >= 900.0 { 6 } else { 3 };
    let gap = 8.0;
    let w = ((ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32).floor();
    for row in items.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (l, v, sub, c) in row {
                widgets::kpi(ui, vec2(w, 84.0), l, v, &clip(sub, 40), *c);
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
}

/// the bill of materials: what each line needs, what a unit costs once that many are bought, and what the line comes to
pub fn bom(ui: &mut Ui, rows: &[Row]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW * (rows.len() as f32 + 1.0) + 4.0), Sense::hover());
    let w = rect.width();
    let cols = [w * 0.36, w * 0.48, w * 0.62, w * 0.78, w * 0.94, w];
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    for (i, h) in ["material", "per run", "needed", "unit", "cost", ""].iter().enumerate() {
        let x0 = if i == 0 { 0.0 } else { cols[i - 1] };
        let g = label_galley(ui, &sk, h, t.text_faint);
        if i == 0 {
            text(&mut cv, g, rect.min.x + 8.0, rect.min.y + 2.0);
        } else {
            text_right(&mut cv, g, r(rect.min.x + x0, rect.min.y, cols[i] - x0 - 8.0, ROW));
        }
    }
    cv.fill(r(rect.min.x, rect.min.y + ROW - 1.0, w, 1.0), t.border);
    let total: f64 = rows.iter().map(|r| r.cost).sum();
    let ink = t.legible(t.warn);
    for (i, row) in rows.iter().enumerate() {
        let y = rect.min.y + ROW * (i as f32 + 1.0);
        // how much of the bill this line is, as a bar that leans into the colour of cost along its foot
        let share = if total > 0.0 { (row.cost / total) as f32 } else { 0.0 };
        let bar = (share * (cols[0] - 8.0)).round();
        if bar >= 2.0 {
            cv.wash_h(r(rect.min.x, y + 1.0, bar, ROW - 2.0), ink.alpha(0.03), ink.alpha(0.20));
            cv.fill(r(rect.min.x, y + ROW - 2.0, bar, 1.0), ink.alpha(0.7));
        }
        put(ui, &mut cv, &clip(&row.name, 34), &sk.faces.body, t.text, rect.min.x + 8.0, y + 1.0);
        let unit = match (row.unit, row.waiting) {
            (Some(u), _) => money(u),
            (None, true) => "…".to_string(),
            (None, false) => "no price".to_string(),
        };
        let unit_ink = if row.unit.is_some() { t.text } else { t.text_faint };
        let cells = [
            (num(some(f64::from(row.per_run))), t.text_dim),
            (num(some(row.quantity)), t.text),
            (unit, unit_ink),
            (if row.unit.is_some() { money(row.cost) } else { "—".into() }, if row.unit.is_some() { ink } else { t.text_faint }),
        ];
        for (k, (s, c)) in cells.iter().enumerate() {
            let x0 = cols[k];
            put_right(ui, &mut cv, s, &sk.faces.body, *c, r(rect.min.x + x0, y, cols[k + 1] - x0 - 8.0, ROW));
        }
        if let Some(n) = &row.note {
            let mark = if row.short > 0.0 { "!" } else { "+" };
            put_right(
                ui,
                &mut cv,
                mark,
                &sk.faces.small,
                if row.short > 0.0 { t.warn } else { t.text_faint },
                r(rect.min.x + cols[4], y, cols[5] - cols[4] - 8.0, ROW),
            );
            let _ = n;
        }
    }
    ui.painter().add(cv.finish());
    // the note behind each mark is read by pointing at the row
    for (i, row) in rows.iter().enumerate() {
        if let Some(n) = &row.note {
            let rr = r(rect.min.x, rect.min.y + ROW * (i as f32 + 1.0), w, ROW);
            ui.interact(rr, egui::Id::unique(("ind-bom", i)), Sense::hover()).on_hover_text(n.clone());
        }
    }
}

/// the install cost of the job, line by line, so that every figure can be checked
pub fn install(ui: &mut Ui, j: &Job, facility: &Structure, activity: Activity) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let Some(c) = &j.install else {
        ui.label(egui::RichText::new("The install cost needs ESI's adjusted prices of the materials.").color(evo_ui::cv::col(t.text_dim)));
        return;
    };
    let scc = evo_industry::scc_surcharge(activity.id());
    let mut lines: Vec<(String, String, C)> = vec![("estimated item value".into(), isk_full(some(c.eiv)), t.text)];
    if j.eiv_gap > 0 {
        lines.push((format!("{} material{} with no adjusted price", j.eiv_gap, if j.eiv_gap == 1 { "" } else { "s" }), "fee understated".into(), t.warn));
    }
    lines.push(("system cost index".into(), format!("{:.2}%", c.system_cost_index * 100.0), t.text));
    lines.push(("index part of the cost".into(), isk_full(some(c.sci_amount)), t.text));
    if c.structure_role_bonus_pct > 0.0 {
        lines.push((
            format!("structure bonus (-{}%)", trim_num(c.structure_role_bonus_pct)),
            format!("-{}", isk_full(some(c.role_bonus_reduction))),
            t.legible(t.ok),
        ));
    }
    lines.push((format!("SCC surcharge ({}%)", trim_num(scc * 100.0)), isk_full(some(c.scc_amount)), t.text));
    lines.push((format!("{} facility tax ({}%)", facility.name, trim_num(facility.tax)), isk_full(some(c.facility_tax_amount)), t.text));
    lines.push(("total install cost".into(), isk_full(some(c.total_job_cost)), t.legible(t.warn)));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW * lines.len() as f32 + 4.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let last = lines.len() - 1;
    for (i, (l, v, ink)) in lines.iter().enumerate() {
        let y = rect.min.y + ROW * i as f32;
        if i == last {
            cv.fill(r(rect.min.x, y - 1.0, rect.width(), 1.0), t.border);
        }
        put(ui, &mut cv, l, &sk.faces.body, if i == last { t.text_hi } else { t.text_dim }, rect.min.x, y);
        put_right(ui, &mut cv, v, &sk.faces.body, *ink, r(rect.min.x, y, rect.width(), ROW));
    }
    ui.painter().add(cv.finish());
}

/// a line of small print under a panel
pub fn note(ui: &mut Ui, s: &str) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new(s).font(sk.faces.small.clone()).color(evo_ui::cv::col(t.text_faint))).wrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status() -> Status {
        Status { books_in: 4, books_total: 4, fetched: Some(100), prices_fetched: Some(40), error: None, quiet_until: None }
    }

    #[test]
    fn the_status_line_says_how_much_is_in_and_how_old() {
        assert_eq!(status_line(&status(), 160), ("books 1m 0s old  ·  prices 2m 0s old".to_string(), Tone::Faint));
        let loading = Status { books_in: 3, ..status() };
        assert_eq!(status_line(&loading, 160), ("asking ESI…  3 of 4 books in".to_string(), Tone::Faint));
        let failed = Status { error: Some("down".into()), ..status() };
        assert_eq!(status_line(&failed, 160), ("books 1m 0s old  ·  prices 2m 0s old  ·  last refresh failed".to_string(), Tone::Warn));
        let down = Status { books_in: 0, error: Some("ESI said no".into()), ..status() };
        assert_eq!(status_line(&down, 160), ("ESI said no".to_string(), Tone::Bad));
        let quiet = Status { quiet_until: Some(190), ..status() };
        assert_eq!(status_line(&quiet, 160), ("ESI asked for quiet  ·  30s left".to_string(), Tone::Warn));
        assert_eq!(status_line(&Status { quiet_until: Some(160), ..status() }, 160).1, Tone::Faint, "quiet is over when the time is up");
        assert_eq!(status_line(&Status { fetched: None, ..status() }, 160), ("asking ESI…".to_string(), Tone::Faint));
    }
}
