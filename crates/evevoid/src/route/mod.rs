//! The route desk: where from and where to, and the way between. `ROUTE` opens it, and `ROUTE jita amarr` plans at once.
//!
//! Three ways are planned by `evo-route`, eve's own route planner replayed to the last bit on the real map: the gate path of fewest jumps,
//! the gate path that prefers high security (a low-security system costs six jumps, a null-security one twelve), and the chain of cyno
//! jumps a capital makes with the isotopes it burns and the fatigue it builds. A route may name up to three stops on the way. The map is
//! baked into the app, so nothing is asked of the network and nothing is sent.
//!
//! Not here: the kill-heat of each system on the way (that is a killboard's data, and the web page reads it from one), a link to a map
//! site, and saved pairs. A web page that has them is one command away.

pub mod model;
mod view;

use egui::Ui;
use evo_route::Galaxy;
use evo_sde::Sde;
use model::{Controls, EXAMPLES, How, Page, Query, Rows, Said, Shown};
use view::{Press, Side};

pub struct Desk {
    c: Controls,
    /// what the boxes say about their names, made again when they change
    said: (Query, Said),
    /// the last plan: its page, or the words for why there is none
    shown: Option<Shown>,
    /// the words after `ROUTE` the page was last opened with
    arg: Option<String>,
    /// how many plans were made (for tests: one for each press, not one for each frame)
    plans: u32,
}

impl Default for Desk {
    fn default() -> Desk {
        Desk::new()
    }
}

impl Desk {
    pub fn new() -> Desk {
        let c = Controls::default();
        Desk { said: (c.query(), Said::default()), c, shown: None, arg: None, plans: 0 }
    }

    /// what is in the boxes and on the buttons (for tests)
    pub fn controls(&self) -> &Controls {
        &self.c
    }

    /// change the boxes and the buttons, as a person would (for tests)
    pub fn controls_mut(&mut self) -> &mut Controls {
        &mut self.c
    }

    /// plan what the boxes say (what the button does; for tests)
    pub fn plot(&mut self) {
        self.plans += 1;
        self.shown = model::plan(Galaxy::baked(), Sde::get(), &self.c.query());
    }

    /// the last plan, if it made a page (for tests)
    pub fn page(&self) -> Option<&Page> {
        match &self.shown {
            Some(Shown::Page(p)) => Some(p),
            _ => None,
        }
    }

    /// why the last plan made no page (for tests)
    pub fn failure(&self) -> Option<&str> {
        match &self.shown {
            Some(Shown::Failed(e)) => Some(e),
            _ => None,
        }
    }

    /// how many plans were made (for tests)
    pub fn plans(&self) -> u32 {
        self.plans
    }

    /// `ROUTE jita amarr`: the first word is where from, the rest where to, and both there means plan at once. The same words again change
    /// nothing, so a page that is redrawn does not forget what was done on it.
    fn take(&mut self, arg: &str) {
        if self.arg.as_deref() == Some(arg) {
            return;
        }
        self.arg = Some(arg.to_string());
        let (from, to) = model::split_command(arg);
        if from.is_empty() {
            return;
        }
        self.c.from = from;
        self.c.to = to;
        self.c.how = How::Shortest;
        if !self.c.to.is_empty() {
            self.plot();
        }
    }

    fn example(&mut self, i: usize) {
        self.c = Controls::of(&EXAMPLES[i].query());
        self.plot();
    }

    /// the page of `ROUTE`
    pub fn show(&mut self, ui: &mut Ui, arg: &str) {
        self.take(arg);
        ui.spacing_mut().item_spacing.y = 12.0;
        let (g, sde) = (Galaxy::baked(), Sde::get());
        let now = self.c.query();
        if self.said.0 != now {
            self.said = (now, model::said(g, sde, &self.c));
        }
        let copyable = self.page().is_some();
        let press = view::planner(ui, &mut self.c, &self.said.1, self.shown.is_some(), copyable);
        match press {
            Press::Plot | Press::Changed => self.plot(),
            Press::Copy => {
                if let Some(p) = self.page() {
                    ui.ctx().copy_text(p.copy.clone());
                }
            }
            Press::Example(i) => self.example(i),
            Press::Fill(side, name) => {
                match side {
                    Side::From => self.c.from = name,
                    Side::To => self.c.to = name,
                }
                self.said.0 = Query::new("\u{0}", "");
            }
            Press::Nothing => {}
        }
        match &self.shown {
            None => view::empty(ui, model::HINT, false),
            Some(Shown::Failed(e)) => view::empty(ui, e, true),
            Some(Shown::Page(p)) => {
                view::tiles(ui, &p.tiles);
                let title = match &p.rows {
                    Rows::Gate(_) => "itinerary",
                    Rows::Jump(_) => "cyno chain",
                };
                view::itinerary(ui, 2, title, &p.note, &p.warnings, |ui| match &p.rows {
                    Rows::Gate(rows) => {
                        view::ribbon(ui, rows);
                        view::gate_rows(ui, rows);
                    }
                    Rows::Jump(rows) => view::jump_rows(ui, rows),
                });
            }
        }
    }
}
