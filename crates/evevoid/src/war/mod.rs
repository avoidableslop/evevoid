//! The war room desk: faction warfare's front line and militias (`FW`) and the incursions on the board (`INC`), live from ESI's public
//! routes.
//!
//! What is on the pages: for `FW`, a tile for each militia (how many systems it holds now, and its pilots), the front line (the twenty
//! systems furthest along toward flipping, with how far, who owns and who holds it, and its state) and the militias' week (kills and
//! victory points); for `INC`, three tiles (how many incursions, how many systems they infest, how many have their boss) and the board
//! (each constellation, its staging system, the phase it is in, whether its boss has come, and its influence). The arithmetic is eve's
//! own (`evo-war`, replayed against eve's `fwBoard`); every figure is ESI's, none made up: a route that has not come says so.
//!
//! Not here: a year of history (flips, kills, corporations, how long each incursion ran), which eve bakes from a public archive the
//! window does not read, the insurgency, sovereignty and the campaigns.

pub mod model;
mod view;

use std::time::Duration;

use egui::Ui;
use evo_esi::{FwStat, FwSystem, Incursion, Listing};
use evo_sde::Sde;
use evo_war::under_attack;

use crate::desk::feed::{Feed, Got};
use crate::grid::Order;
use model::{FrontCol, IncCol, MilitiaCol, Status, status_line};

pub struct Desk {
    front: Order<FrontCol>,
    militias: Order<MilitiaCol>,
    incursions: Order<IncCol>,
}

impl Default for Desk {
    fn default() -> Desk {
        Desk::new()
    }
}

/// how a page reads the routes it needs: for each, when it was asked for if it has come, and why it failed if it did
fn status(feed: &Feed, routes: &[(Option<u64>, Option<&str>)]) -> Status {
    model::status_of(routes, feed.blocked_until())
}

impl Desk {
    pub fn new() -> Desk {
        Desk { front: model::front_start(), militias: model::militia_start(), incursions: Order(None) }
    }

    /// how the three tables are ordered (for tests)
    pub fn orders(&self) -> (Order<FrontCol>, Order<MilitiaCol>, Order<IncCol>) {
        (self.front, self.militias, self.incursions)
    }

    /// the page of `FW`
    pub fn show_fw(&mut self, ui: &mut Ui, feed: &Feed, animate: bool) {
        let sde = Sde::get();
        let now = feed.now();
        let systems = feed.fw_systems();
        let stats = feed.fw_stats();
        let s = status(
            feed,
            &[(systems.data.as_ref().map(|l| l.fetched), systems.error.as_deref()), (stats.data.as_ref().map(|l| l.fetched), stats.error.as_deref())],
        );
        if animate {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        ui.spacing_mut().item_spacing.y = 12.0;

        let sys: &[FwSystem] = systems.data.as_deref().map_or(&[], |l| l.rows.as_slice());
        let stat: &[FwStat] = stats.data.as_deref().map_or(&[], |l| l.rows.as_slice());
        let hot = under_attack(sys);
        let line = match &systems.data {
            Some(_) => {
                let (_, others) = model::tiles(sys, stat);
                let mut l = format!("{hot} of {} systems under attack", sys.len());
                if others > 0 {
                    l.push_str(&format!("  ·  {others} held by pirate factions"));
                }
                l
            }
            None => "four militias, one front".to_string(),
        };
        evo_ui::widgets::panel(ui, true, |ui| view::header(ui, "FW", "faction warfare", "Faction warfare", &line, &status_line(&s, now)));

        if systems.data.is_some() {
            let (tiles, _) = model::tiles(sys, stat);
            view::militia_tiles(ui, &tiles);
        }

        // the front line
        match &systems.data {
            Some(_) if hot > 0 => {
                let rows = model::front(sys, sde);
                let at = model::front_order(&rows, self.front);
                if let Some(c) = view::front(ui, &rows, &at, self.front, hot) {
                    self.front.click(c, c.words());
                }
            }
            Some(_) => view::empty(ui, 1, "front line", "Nothing is under attack right now: every system is quiet.", false),
            None => {
                let (line, bad) = model::missing(systems.error.as_deref());
                view::empty(ui, 1, "front line", &line, bad);
            }
        }

        // the militias
        match &stats.data {
            Some(_) if !stat.is_empty() => {
                let rows = model::militias(stat);
                let at = model::militia_order(&rows, self.militias);
                if let Some(c) = view::militias(ui, &rows, &at, self.militias) {
                    self.militias.click(c, c.words());
                }
            }
            Some(_) => view::empty(ui, 2, "militias", "ESI listed no militia.", true),
            None => {
                let (line, bad) = model::missing(stats.error.as_deref());
                view::empty(ui, 2, "militias", &line, bad);
            }
        }
        view::note(
            ui,
            "live from ESI /fw/systems and /fw/stats. the tiles count who occupies each system; the militias' table is ESI's own tally, which can \
             differ by a system. a system's contest is its victory points over its threshold, held between 0 and 100. a year of flips, kills \
             and corporations stays on the web for now.",
        );
    }

    /// the page of `INC`
    pub fn show_inc(&mut self, ui: &mut Ui, feed: &Feed, animate: bool) {
        let sde = Sde::get();
        let now = feed.now();
        let list: Got<Listing<Incursion>> = feed.incursions();
        let s = status(feed, &[(list.data.as_ref().map(|l| l.fetched), list.error.as_deref())]);
        if animate {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        ui.spacing_mut().item_spacing.y = 12.0;
        let rows = list.data.as_deref().map(|l| model::incursions(&l.rows, sde));
        let line = match &rows {
            Some(r) if r.is_empty() => "none on the board right now".to_string(),
            Some(r) => format!("{} on the board, constellation by constellation", r.len()),
            None => "Sansha's Nation, live".to_string(),
        };
        evo_ui::widgets::panel(ui, true, |ui| view::header(ui, "INC", "incursions", "Incursions", &line, &status_line(&s, now)));
        match rows {
            Some(rows) if !rows.is_empty() => {
                view::inc_tiles(ui, model::inc_counts(&rows));
                let at = model::inc_order(&rows, self.incursions);
                if let Some(c) = view::incursions(ui, &rows, &at, self.incursions) {
                    self.incursions.click(c, c.words());
                }
            }
            Some(_) => view::empty(ui, 1, "on the board", "No incursion is on the board right now.", false),
            None => {
                let (line, bad) = model::missing(list.error.as_deref());
                view::empty(ui, 1, "on the board", &line, bad);
            }
        }
        view::note(
            ui,
            "live from ESI /incursions. influence is as ESI reports it, rounded to a whole percent. how long each incursion ran, and a \
             year of them, stays on the web for now.",
        );
    }
}
