//! The pieces of the intel desk, drawn the way the rest of the app is: whole pixels, the colours and type of the style in force.

use egui::{Ui, vec2};
use evo_intel::{DscanRow, SigRow};
use evo_ui::Skin;
use evo_ui::cv::col;
use evo_ui::widgets::{self, Head, Tone};

use super::model::{ContactCol, Pilot, PilotCol, Roster, SigCol, notes, sec_text, tops};
use crate::grid::Order;
use crate::grid::view::{Cell, Col, clip, table};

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
                0 => Cell::new(q.name.clone(), t.text),
                1 => Cell::new(q.corp.clone().unwrap_or_else(|| "-".into()), t.text_dim),
                2 => Cell::new(q.alliance.clone().unwrap_or_else(|| "-".into()), if q.alliance.is_some() { acc } else { t.text_dim }),
                _ => Cell::new(sec_text(q.sec), if q.sec.is_some_and(|s| s < 0.0) { bad } else { t.text }),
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
                0 => Cell::new(q.name.clone(), t.text),
                1 => Cell::new(q.type_name.clone(), acc),
                _ => Cell::new(q.distance.clone(), t.text_dim),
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
                0 => Cell::new(q.code.clone(), acc),
                1 => Cell::new(q.name.clone(), t.text),
                2 => Cell::new(q.kind.clone(), t.text_dim),
                _ => Cell::new(q.strength.clone(), t.text),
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
