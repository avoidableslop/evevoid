//! The pieces of the war room desk, drawn the way the rest of the app is: whole pixels, the colours and type of the style in force.

use egui::{Sense, Ui, vec2};
use evo_core::format::num;
use evo_theme::C;
use evo_ui::Skin;
use evo_ui::cv::{Cv, col, r};
use evo_ui::widgets::{self, Head, galley, spaced, text, text_right};
use evo_war::{color_of, sec_band, sec_color, sec_str};

use super::model::{Front, FrontCol, Inc, IncCol, Militia, MilitiaCol, Tile, Tone, plural, war_text};
use crate::grid::Order;
use crate::grid::view::{Cell, Col, ROW, clip, table_of};

/// the colour of a faction, as the theme can read it
fn faction_ink(t: &evo_theme::Theme, id: u32) -> C {
    t.legible(C::hex(color_of(id)))
}

/// what the page opens with: which desk it is, what it is about, and how fresh what it read is
pub fn header(ui: &mut Ui, code: &str, kind: &str, title: &str, line: &str, status: &(String, Tone)) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 76.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let g = spaced(ui, code, &sk.faces.micro, t.accent_text(), 2.0);
    let w = text(&mut cv, g, rect.min.x, rect.min.y + 2.0);
    cv.fill(r(rect.min.x + w + 8.0, rect.min.y + 2.0, 1.0, 12.0), t.border.lerp(t.text_faint, 0.4));
    let g = spaced(ui, kind, &sk.faces.micro, t.text_dim, 1.6);
    text(&mut cv, g, rect.min.x + w + 18.0, rect.min.y + 2.0);
    text(&mut cv, galley(ui, title, &sk.faces.head, t.text), rect.min.x, rect.min.y + 22.0);
    text(&mut cv, galley(ui, line, &sk.faces.body, t.text_dim), rect.min.x, rect.min.y + 54.0);
    let ink = match status.1 {
        Tone::Faint => t.text_faint,
        Tone::Warn => t.warn,
        Tone::Bad => t.err,
    };
    text_right(&mut cv, galley(ui, &status.0, &sk.faces.small, ink), r(rect.min.x, rect.min.y, rect.width(), 18.0));
    ui.painter().add(cv.finish());
}

/// a row of tiles as wide as the page, `n` to a row
fn strip(ui: &mut Ui, n: usize, add: impl FnOnce(&mut Ui, f32)) {
    let gap = 8.0;
    let w = ((ui.available_width() - (n as f32 - 1.0) * gap) / n as f32).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        add(ui, w);
    });
}

/// four tiles, one a militia: how many systems it holds, in its own colour
pub fn militia_tiles(ui: &mut Ui, tiles: &[Tile]) {
    strip(ui, tiles.len().max(1), |ui, w| {
        for tile in tiles {
            let sub = tile.pilots.map_or("no stats yet".to_string(), |p| format!("{} pilots", num(Some(p))));
            widgets::kpi(ui, vec2(w, 84.0), &format!("{} holds", tile.name.to_lowercase()), &tile.held.to_string(), &sub, Some(C::hex(color_of(tile.id))));
        }
    });
}

/// three tiles over the incursions
pub fn inc_tiles(ui: &mut Ui, (on_board, infested, bosses): (usize, usize, usize)) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    strip(ui, 3, |ui, w| {
        widgets::kpi(ui, vec2(w, 84.0), "on the board", &on_board.to_string(), plural(on_board, "incursion", "incursions"), Some(t.red));
        widgets::kpi(ui, vec2(w, 84.0), "systems infested", &infested.to_string(), "in all", None);
        widgets::kpi(ui, vec2(w, 84.0), "with their boss", &bosses.to_string(), plural(bosses, "incursion", "incursions"), None);
    });
}

const FRONT: [Col<FrontCol>; 6] = [
    Col { label: "system", end: 0.17, right: false, key: Some(FrontCol::System) },
    Col { label: "region", end: 0.34, right: false, key: Some(FrontCol::Region) },
    Col { label: "sec", end: 0.43, right: true, key: Some(FrontCol::Sec) },
    Col { label: "contest", end: 0.65, right: true, key: Some(FrontCol::Contest) },
    Col { label: "war", end: 0.85, right: false, key: Some(FrontCol::War) },
    Col { label: "state", end: 1.0, right: false, key: Some(FrontCol::State) },
];

const MILITIAS: [Col<MilitiaCol>; 5] = [
    Col { label: "militia", end: 0.30, right: false, key: Some(MilitiaCol::Militia) },
    Col { label: "systems", end: 0.45, right: true, key: Some(MilitiaCol::Systems) },
    Col { label: "pilots", end: 0.62, right: true, key: Some(MilitiaCol::Pilots) },
    Col { label: "kills last week", end: 0.82, right: true, key: Some(MilitiaCol::Kills) },
    Col { label: "points last week", end: 1.0, right: true, key: Some(MilitiaCol::Points) },
];

const INCURSIONS: [Col<IncCol>; 7] = [
    Col { label: "constellation", end: 0.18, right: false, key: Some(IncCol::Constellation) },
    Col { label: "region", end: 0.34, right: false, key: Some(IncCol::Region) },
    Col { label: "staging", end: 0.50, right: false, key: Some(IncCol::Staging) },
    Col { label: "systems", end: 0.59, right: true, key: Some(IncCol::Systems) },
    Col { label: "phase", end: 0.74, right: false, key: Some(IncCol::Phase) },
    Col { label: "boss", end: 0.82, right: false, key: Some(IncCol::Boss) },
    Col { label: "influence", end: 1.0, right: true, key: Some(IncCol::Influence) },
];

/// the colour of a contest gauge: green while the holder is far from flipping it, amber from half, red from four fifths
fn contest_ink(t: &evo_theme::Theme, contest: u32) -> C {
    if contest >= 80 {
        t.err
    } else if contest >= 50 {
        t.warn
    } else {
        t.ok
    }
}

/// the colour of the state of a contested system: contested is a warning, the others are the danger
fn state_ink(t: &evo_theme::Theme, state: &str) -> C {
    if state == "contested" { t.warn } else { t.err }
}

pub fn front(ui: &mut Ui, rows: &[Front], at: &[usize], order: Order<FrontCol>, hot: usize) -> Option<FrontCol> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let mut pressed = None;
    widgets::panel(ui, false, |ui| {
        let note = format!("{} of {} systems under attack, furthest along first", rows.len(), hot);
        widgets::head(ui, Head { n: Some(1), title: "front line", note: &note, count: Some(rows.len()), ..Head::default() });
        ui.add_space(4.0);
        let cell = |row: usize, c: usize| {
            let q = &rows[at[row]];
            match c {
                0 => Cell::new(q.row.name.clone(), t.text),
                1 => Cell::new(q.region.clone(), t.text_dim),
                2 => match q.row.security {
                    Some(s) => Cell::new(format!("{} · {}", sec_str(s), sec_band(s).short()), t.legible(C::hex(sec_color(s)))),
                    None => Cell::new("-", t.text_dim),
                },
                3 => Cell::new(format!("{}%", q.row.contest), t.text_dim).with_bar(q.row.contest as f32 / 100.0, contest_ink(&t, q.row.contest)),
                4 => Cell::new(war_text(q.row.owner, q.row.occupier), q.row.occupier.map_or(t.text_dim, |id| faction_ink(&t, id))),
                _ => Cell::new(q.row.state.clone(), state_ink(&t, &q.row.state)),
            }
        };
        let tip = |row: usize| {
            let q = &rows[at[row]];
            Some(format!("system {}  ·  {} of the capture's points", q.row.id, q.row.contest))
        };
        pressed = table_of(ui, "front", &FRONT, order, rows.len(), ROW * (evo_war::FRONT_TOP as f32 + 1.0), &cell, &tip);
    });
    pressed
}

pub fn militias(ui: &mut Ui, rows: &[Militia], at: &[usize], order: Order<MilitiaCol>) -> Option<MilitiaCol> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let mut pressed = None;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(2), title: "militias", note: "last week", count: Some(rows.len()), ..Head::default() });
        ui.add_space(4.0);
        let n = |x: f64| num(Some(x));
        let cell = |row: usize, c: usize| {
            let q = &rows[at[row]];
            match c {
                0 => Cell::new(q.name.clone(), faction_ink(&t, q.score.id)),
                1 => Cell::new(n(q.score.systems_controlled), t.text),
                2 => Cell::new(n(q.score.pilots), t.text_dim),
                3 => Cell::new(n(q.score.kills_last_week), t.text),
                _ => Cell::new(n(q.score.victory_points_last_week), t.text),
            }
        };
        pressed = table_of(ui, "militias", &MILITIAS, order, rows.len(), ROW * 8.0, &cell, &|_| None);
    });
    pressed
}

/// the colour of a phase of an incursion: Sansha's Nation settles in (established), moves (mobilizing), and leaves (withdrawing)
fn phase_ink(t: &evo_theme::Theme, state: &str) -> C {
    match state {
        "established" => t.legible(C::hex(0xe06d00)),
        "mobilizing" => t.legible(C::hex(0xf8c20d)),
        "withdrawing" => t.legible(C::hex(0xb270df)),
        _ => t.text_dim,
    }
}

pub fn incursions(ui: &mut Ui, rows: &[Inc], at: &[usize], order: Order<IncCol>) -> Option<IncCol> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let mut pressed = None;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(1), title: "on the board", count: Some(rows.len()), ..Head::default() });
        ui.add_space(4.0);
        let cell = |row: usize, c: usize| {
            let q = &rows[at[row]];
            match c {
                0 => Cell::new(q.name.clone(), t.text),
                1 => Cell::new(q.region.clone(), t.text_dim),
                2 => Cell::new(q.staging.clone(), t.legible(t.red)),
                3 => Cell::new(q.row.infested.to_string(), t.text),
                4 => Cell::new(q.row.state.clone(), phase_ink(&t, &q.row.state)),
                5 => Cell::new(if q.row.boss { "boss" } else { "-" }, if q.row.boss { t.err } else { t.text_faint }),
                _ => Cell::new(format!("{}%", q.row.influence), t.text_dim).with_bar(q.row.influence.min(100) as f32 / 100.0, t.legible(t.red)),
            }
        };
        let tip = |row: usize| {
            let q = &rows[at[row]];
            Some(format!("constellation {}  ·  staging system {}", q.row.constellation, q.row.staging))
        };
        pressed = table_of(ui, "incursions", &INCURSIONS, order, rows.len(), ROW * 13.0, &cell, &tip);
    });
    pressed
}

/// what stands where a table will be: why there is none
pub fn empty(ui: &mut Ui, n: usize, title: &str, line: &str, bad: bool) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    widgets::panel(ui, false, |ui| {
        widgets::head(ui, Head { n: Some(n), title, ..Head::default() });
        ui.add_space(10.0);
        ui.add(egui::Label::new(egui::RichText::new(line).font(sk.faces.body.clone()).color(col(if bad { t.warn } else { t.text_dim }))).wrap());
        ui.add_space(6.0);
    });
}

/// a line of small print under a page
pub fn note(ui: &mut Ui, s: &str) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.add_space(2.0);
    ui.add(egui::Label::new(egui::RichText::new(clip(s, 400)).font(sk.faces.small.clone()).color(col(t.text_faint))).wrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> evo_theme::Theme {
        evo_theme::Look::build(&evo_theme::Settings::default(), None).theme
    }

    #[test]
    fn a_contest_is_green_far_from_flipping_amber_from_half_and_red_from_four_fifths() {
        let t = theme();
        assert_eq!(contest_ink(&t, 0), t.ok);
        assert_eq!(contest_ink(&t, 49), t.ok);
        assert_eq!(contest_ink(&t, 50), t.warn);
        assert_eq!(contest_ink(&t, 79), t.warn);
        assert_eq!(contest_ink(&t, 80), t.err);
        assert_eq!(contest_ink(&t, 100), t.err);
    }

    #[test]
    fn a_contested_system_is_a_warning_and_the_other_states_the_danger() {
        let t = theme();
        assert_eq!(state_ink(&t, "contested"), t.warn);
        assert_eq!(state_ink(&t, "vulnerable"), t.err);
        assert_eq!(state_ink(&t, "captured"), t.err);
    }

    #[test]
    fn each_phase_of_an_incursion_has_its_own_colour_and_an_unknown_one_is_dim() {
        let t = theme();
        let inks = ["established", "mobilizing", "withdrawing"].map(|p| phase_ink(&t, p));
        assert_ne!(inks[0], inks[1]);
        assert_ne!(inks[1], inks[2]);
        assert_ne!(inks[0], inks[2]);
        assert!(inks.iter().all(|c| *c != t.text_dim));
        assert_eq!(phase_ink(&t, "something new"), t.text_dim);
        assert_eq!(phase_ink(&t, "established"), t.legible(C::hex(0xe06d00)));
        assert_eq!(phase_ink(&t, "mobilizing"), t.legible(C::hex(0xf8c20d)));
        assert_eq!(phase_ink(&t, "withdrawing"), t.legible(C::hex(0xb270df)));
    }

    #[test]
    fn a_faction_is_drawn_in_its_own_colour() {
        let t = theme();
        assert_eq!(faction_ink(&t, 500001), t.legible(C::hex(0x41e8ca)));
        assert_ne!(faction_ink(&t, 500001), faction_ink(&t, 500002));
        assert_eq!(faction_ink(&t, 12), t.legible(C::hex(0x8a8f98)), "one nobody knows is grey");
    }
}
