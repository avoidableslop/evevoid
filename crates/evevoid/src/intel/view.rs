//! The pieces of the intel desk, drawn the way the rest of the app is: whole pixels, the colours and type of the style in force.

use egui::{Role, Sense, Ui, WidgetInfo, vec2};
use evo_intel::{DscanRow, SigRow};
use evo_theme::C;
use evo_ui::Skin;
use evo_ui::cv::{Cv, col, r};
use evo_ui::widgets::{self, Head, Tone, galley, label_galley, text};

use super::model::{ContactCol, Dir, Order, Pilot, PilotCol, Roster, SigCol, notes, sec_text, tops};

const ROW: f32 = 22.0;
/// a table shows this much of its rows and scrolls the rest, as the web's do
const TABLE_MAX: f32 = 420.0;

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

/// what a press in the paste panel asks for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Nothing,
    Check,
    Clear,
}

/// what the paste panel shows besides the box: what the last check made of the paste, and what is being waited for
pub struct PasteLine<'a> {
    pub sniffed: &'a str,
    pub waiting: Option<&'a str>,
}

pub fn paste(ui: &mut Ui, id: egui::Id, text_: &mut String, line: &PasteLine<'_>) -> Press {
    let note = if line.sniffed.is_empty() { "local  ·  dscan  ·  sigs".to_string() } else { format!("sniffed: {}", line.sniffed) };
    widgets::head(ui, Head { n: Some(1), title: "paste intel", note: &note, ..Head::default() });
    ui.add_space(8.0);
    widgets::area(
        ui,
        id,
        text_,
        "paste a local member list, a d-scan result or a probe scan\n\nlocal: one pilot name per line\ndscan: name, type and distance in columns\nsigs: ABC-123 codes",
        190.0,
    );
    ui.add_space(8.0);
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let mut press = Press::Nothing;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let busy = line.waiting.is_some();
        let label = if busy { "resolving…" } else { "check" };
        if widgets::button(ui, label, Tone::Primary, false, !busy && !text_.trim().is_empty()).clicked() {
            press = Press::Check;
        }
        if widgets::button(ui, "clear", Tone::Ghost, false, !busy && !text_.is_empty()).clicked() {
            press = Press::Clear;
        }
        let hint = match (line.waiting, line.sniffed) {
            (Some(w), _) => format!("{w}…"),
            (None, "dscan" | "sigs") => "read on this machine: nothing was sent anywhere, nothing is stored".to_string(),
            (None, _) => "names resolve via ESI. nothing is stored: the parse never leaves this machine".to_string(),
        };
        ui.label(egui::RichText::new(hint).font(sk.faces.small.clone()).color(col(if busy { t.warn } else { t.text_faint })));
    });
    press
}

/// the three tiles above a roster: how many pilots, and the alliance and the corporation with the most of them
pub fn tiles(ui: &mut Ui, pilots: &[Pilot]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (alliances, corps) = tops(pilots);
    let first = |v: &[(String, usize)]| v.first().map_or(("-".to_string(), 0), |(n, c)| (clip(n, 34), *c));
    let (a, c) = (first(&alliances), first(&corps));
    let sub = |n: usize| format!("{n} pilot{}", if n == 1 { "" } else { "s" });
    let gap = 8.0;
    let w = ((ui.available_width() - 2.0 * gap) / 3.0).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        widgets::kpi(ui, vec2(w, 84.0), "pilots", &pilots.len().to_string(), "in this local", Some(t.red));
        widgets::kpi(ui, vec2(w, 84.0), "top alliance", &a.0, &sub(a.1), None);
        widgets::kpi(ui, vec2(w, 84.0), "top corp", &c.0, &sub(c.1), None);
    });
}

/// one cell of a table: its text and its ink
pub struct Cell {
    pub text: String,
    pub ink: C,
}

/// a column: what it is called, where it ends (a share of the table's width), which way its text sits, and what it sorts by (none: it is
/// not a sort column)
pub struct Col<K> {
    pub label: &'static str,
    pub end: f32,
    pub right: bool,
    pub key: Option<K>,
}

/// the little triangle that says which way a column runs: up for A to Z and least first, down for the other way
fn arrow(cv: &mut Cv, x: f32, y: f32, dir: Dir, c: C) {
    for k in 0..3 {
        let (w, off) = (1.0 + 2.0 * k as f32, 2.0 - k as f32);
        let row = if dir == Dir::Up { k as f32 } else { 2.0 - k as f32 };
        cv.fill(r(x + off, y + row, w, 1.0), c);
    }
}

/// a table: the header (a press on a sortable column's name comes back as its key), and the rows, of which only those in view are drawn.
/// `tip` is what pointing at a row says.
pub fn table<K: Copy + PartialEq>(
    ui: &mut Ui,
    name: &'static str,
    cols: &[Col<K>],
    order: Order<K>,
    rows: usize,
    cell: &dyn Fn(usize, usize) -> Cell,
    tip: &dyn Fn(usize) -> Option<String>,
) -> Option<K> {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        table_inside(ui, name, cols, order, rows, cell, tip)
    })
    .inner
}

fn table_inside<K: Copy + PartialEq>(
    ui: &mut Ui,
    name: &'static str,
    cols: &[Col<K>],
    order: Order<K>,
    rows: usize,
    cell: &dyn Fn(usize, usize) -> Cell,
    tip: &dyn Fn(usize) -> Option<String>,
) -> Option<K> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let w = ui.available_width();
    let mut pressed = None;
    // the header
    let (head, _) = ui.allocate_exact_size(vec2(w, ROW), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    for (i, c) in cols.iter().enumerate() {
        let x0 = if i == 0 { 0.0 } else { cols[i - 1].end };
        let cell_rect = r(head.min.x + (w * x0).round(), head.min.y, (w * (c.end - x0)).round(), ROW);
        let dir = c.key.and_then(|k| order.dir_of(k));
        let mut resp = None;
        if c.key.is_some() {
            let rs = ui.interact(cell_rect, egui::Id::unique(("intel-th", name, i)), Sense::click());
            rs.widget_info(|| WidgetInfo::labeled(Role::Button, true, c.label));
            resp = Some(rs);
        }
        let hov = resp.as_ref().is_some_and(egui::Response::hovered);
        let ink = if dir.is_some() || hov { t.text_hi } else { t.text_faint };
        let g = label_galley(ui, &sk, c.label, ink);
        let inner = r(cell_rect.min.x + 8.0, cell_rect.min.y, cell_rect.width() - 16.0, ROW);
        let gw = g.size().x;
        let tx = if c.right { inner.max.x - gw - if dir.is_some() { 12.0 } else { 0.0 } } else { inner.min.x };
        text(&mut cv, g, tx.round(), cell_rect.min.y + 2.0);
        if let Some(d) = dir {
            arrow(&mut cv, (tx + gw + 6.0).round(), cell_rect.min.y + 8.0, d, t.red);
        }
        if let Some(rs) = resp {
            if rs.clicked() {
                pressed = c.key;
            }
            rs.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }
    cv.fill(r(head.min.x, head.min.y + ROW - 1.0, w, 1.0), t.border);
    ui.painter().add(cv.finish());

    // the rows: a window onto them, drawing only what is in it
    {
        egui::ScrollArea::vertical().id_salt(("intel-rows", name)).max_height(TABLE_MAX).auto_shrink([false, true]).show_rows(ui, ROW, rows, |ui, range| {
            let inner_w = ui.available_width();
            let first = range.start;
            let (rect, _) = ui.allocate_exact_size(vec2(inner_w, ROW * range.len() as f32), Sense::hover());
            let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
            for (k, row) in range.enumerate() {
                let rr = r(rect.min.x, rect.min.y + ROW * k as f32, inner_w, ROW);
                if (first + k) % 2 == 1 {
                    cv.fill(rr, t.text.alpha(0.025));
                }
                for (i, c) in cols.iter().enumerate() {
                    let x0 = if i == 0 { 0.0 } else { cols[i - 1].end };
                    let cr = r(rr.min.x + (inner_w * x0).round(), rr.min.y, (inner_w * (c.end - x0)).round(), ROW);
                    let cell = cell(row, i);
                    let g = galley(ui, &clip(&cell.text, 60), &sk.faces.body, cell.ink);
                    if c.right {
                        let x = cr.max.x - 8.0 - g.size().x;
                        text(&mut cv, g, x.round(), cr.min.y + 1.0);
                    } else {
                        text(&mut cv, g, cr.min.x + 8.0, cr.min.y + 1.0);
                    }
                }
            }
            ui.painter().add(cv.finish());
            for (k, row) in (first..first + (rect.height() / ROW) as usize).enumerate() {
                if let Some(s) = tip(row) {
                    let rr = r(rect.min.x, rect.min.y + ROW * k as f32, inner_w, ROW);
                    ui.interact(rr, egui::Id::unique(("intel-row", name, row)), Sense::hover()).on_hover_text(s);
                }
            }
        });
    }
    pressed
}

pub const PILOTS: [Col<PilotCol>; 4] = [
    Col { label: "pilot", end: 0.30, right: false, key: Some(PilotCol::Pilot) },
    Col { label: "corp", end: 0.58, right: false, key: Some(PilotCol::Corp) },
    Col { label: "alliance", end: 0.86, right: false, key: Some(PilotCol::Alliance) },
    Col { label: "sec", end: 1.0, right: true, key: Some(PilotCol::Sec) },
];

pub const CONTACTS: [Col<ContactCol>; 3] = [
    Col { label: "name", end: 0.38, right: false, key: Some(ContactCol::Name) },
    Col { label: "type", end: 0.78, right: false, key: Some(ContactCol::Type) },
    Col { label: "dist", end: 1.0, right: true, key: Some(ContactCol::Dist) },
];

pub const SIGS: [Col<SigCol>; 4] = [
    Col { label: "code", end: 0.16, right: false, key: Some(SigCol::Code) },
    Col { label: "site", end: 0.52, right: false, key: Some(SigCol::Site) },
    Col { label: "type", end: 0.84, right: false, key: Some(SigCol::Type) },
    Col { label: "str", end: 1.0, right: true, key: Some(SigCol::Str) },
];

/// the roster: its panel, its notes, its table. `at` is the order the rows are shown in.
pub fn pilots(ui: &mut Ui, roster: &Roster, at: &[usize], order: Order<PilotCol>) -> Option<PilotCol> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (acc, bad) = (t.legible(t.red), t.legible(t.err));
    let mut pressed = None;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(2), title: "pilots", count: Some(roster.pilots.len()), ..Head::default() });
        ui.add_space(4.0);
        let p = &roster.pilots;
        let cell = |row: usize, c: usize| {
            let q = &p[at[row]];
            match c {
                0 => Cell { text: q.name.clone(), ink: t.text },
                1 => Cell { text: q.corp.clone().unwrap_or_else(|| "-".into()), ink: t.text_dim },
                2 => Cell { text: q.alliance.clone().unwrap_or_else(|| "-".into()), ink: if q.alliance.is_some() { acc } else { t.text_dim } },
                _ => Cell { text: sec_text(q.sec), ink: if q.sec.is_some_and(|s| s < 0.0) { bad } else { t.text } },
            }
        };
        let tip = |row: usize| {
            let q = &p[at[row]];
            Some(format!(
                "pilot {}  ·  corp {}  ·  alliance {}",
                q.id,
                q.corp_id.map_or("none".into(), |i| i.to_string()),
                q.alliance_id.map_or("none".into(), |i| i.to_string())
            ))
        };
        pressed = table(ui, "pilots", &PILOTS, order, p.len(), &cell, &tip);
        for line in notes(roster) {
            note(ui, &line);
        }
    });
    pressed
}

/// what a directional scan holds: how many of each kind, most first, as marks above the table
fn kinds(ui: &mut Ui, counts: &[(String, usize)]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (name, n) in counts.iter().take(14) {
            widgets::chip(ui, &format!("{n} {}", clip(name, 24)), t.red);
        }
        if counts.len() > 14 {
            ui.label(egui::RichText::new(format!("and {} more kinds", counts.len() - 14)).font(sk.faces.small.clone()).color(col(t.text_faint)));
        }
    });
}

pub fn dscan(ui: &mut Ui, rows: &[DscanRow], counts: &[(String, usize)], at: &[usize], order: Order<ContactCol>) -> Option<ContactCol> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let acc = t.legible(t.red);
    let mut pressed = None;
    widgets::panel(ui, false, |ui| {
        let note =
            format!("{} contact{}  ·  {} kind{}", rows.len(), if rows.len() == 1 { "" } else { "s" }, counts.len(), if counts.len() == 1 { "" } else { "s" });
        widgets::head(ui, Head { n: Some(2), title: "d-scan", note: &note, ..Head::default() });
        ui.add_space(6.0);
        kinds(ui, counts);
        ui.add_space(8.0);
        let cell = |row: usize, c: usize| {
            let q = &rows[at[row]];
            match c {
                0 => Cell { text: q.name.clone(), ink: t.text },
                1 => Cell { text: q.type_name.clone(), ink: acc },
                _ => Cell { text: q.distance.clone(), ink: t.text_dim },
            }
        };
        pressed = table(ui, "dscan", &CONTACTS, order, rows.len(), &cell, &|_| None);
    });
    pressed
}

pub fn sigs(ui: &mut Ui, rows: &[SigRow], at: &[usize], order: Order<SigCol>) -> Option<SigCol> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let acc = t.legible(t.red);
    let mut pressed = None;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(2), title: "signatures", note: &format!("{} sigs", rows.len()), count: Some(rows.len()), ..Head::default() });
        ui.add_space(4.0);
        let cell = |row: usize, c: usize| {
            let q = &rows[at[row]];
            match c {
                0 => Cell { text: q.code.clone(), ink: acc },
                1 => Cell { text: q.name.clone(), ink: t.text },
                2 => Cell { text: q.kind.clone(), ink: t.text_dim },
                _ => Cell { text: q.strength.clone(), ink: t.text },
            }
        };
        pressed = table(ui, "sigs", &SIGS, order, rows.len(), &cell, &|_| None);
    });
    pressed
}

/// what stands where the results will be: why there are none
pub fn empty(ui: &mut Ui, line: &str, bad: bool) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(2), title: "results", ..Head::default() });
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
