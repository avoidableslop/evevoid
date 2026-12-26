//! The fittings desk: paste a fit and read what the ship can do. `FIT` opens it.
//!
//! A fit in EFT form (the game's own copy of a fitting, or the export of any fitting tool) is worked out by `evo-fit`, eve's fitting engine
//! replayed on a thousand fits: resources against what the hull has, the three layers of defence with their resists and what repairs them,
//! the capacitor over two hours, speed and warp, targeting, and each weapon's damage. Nothing is sent anywhere and nothing is stored.
//!
//! Skills are all at level V, damage is against an even profile and there is no target. Not here: editing a fit module by module, swapping
//! a module and seeing what changes, the damage profile and the skill levels as settings, projected effects (webs, repairs and
//! neutralisers from other ships), fleet boosts, heat, comparing fits, and prices. A web page that has them is one command away.

pub mod model;
mod view;

use egui::Ui;

use crate::grid::Order;
use model::{EXAMPLES, Report, WeaponCol, weapon_order};
use view::Press;

pub struct Desk {
    text: String,
    /// the last paste that was worked out: its report, or the words for why there is none
    result: Option<Result<Report, String>>,
    order: Order<WeaponCol>,
    /// the weapon rows in the order they are shown in, made again when the fit or the order changes
    at: Vec<usize>,
    dirty: bool,
    /// the next example the button puts in the box
    next_example: usize,
    /// how many times a paste was worked out (for tests: once for each paste, not once a frame)
    analysed: u32,
}

impl Default for Desk {
    fn default() -> Desk {
        Desk::new()
    }
}

impl Desk {
    pub fn new() -> Desk {
        Desk { text: String::new(), result: None, order: model::start_order(), at: Vec::new(), dirty: false, next_example: 0, analysed: 0 }
    }

    /// what is in the paste box (for tests)
    pub fn text(&self) -> &str {
        &self.text
    }

    /// put text in the paste box, as a paste would (for tests)
    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
    }

    /// work out what is in the box now (what the button does; for tests)
    pub fn analyse(&mut self) {
        self.analysed += 1;
        self.result = Some(model::read(&self.text));
        self.dirty = true;
    }

    /// the report of the last paste, if it made one (for tests)
    pub fn report(&self) -> Option<&Report> {
        self.result.as_ref().and_then(|r| r.as_ref().ok())
    }

    /// why the last paste made no report (for tests)
    pub fn error(&self) -> Option<&str> {
        self.result.as_ref().and_then(|r| r.as_ref().err()).map(String::as_str)
    }

    pub fn order(&self) -> Order<WeaponCol> {
        self.order
    }

    /// how many times a paste was worked out (for tests)
    pub fn analysed(&self) -> u32 {
        self.analysed
    }

    fn clear(&mut self) {
        self.text.clear();
        self.result = None;
        self.at.clear();
        self.dirty = false;
    }

    fn arrange(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.at = self.report().map_or_else(Vec::new, |r| weapon_order(&r.weapons, self.order));
    }

    /// the page of `FIT`; the words after the code are not used (what to look at is pasted)
    pub fn show(&mut self, ui: &mut Ui, _arg: &str) {
        ui.spacing_mut().item_spacing.y = 12.0;
        let note = match &self.result {
            Some(Ok(r)) => format!("{} · {}", r.ship, r.name),
            _ => "EFT".to_string(),
        };
        let id = egui::Id::unique("fit-paste");
        let shown = self.report().is_some();
        let press = {
            let text = &mut self.text;
            evo_ui::widgets::panel(ui, true, |ui| view::paste(ui, id, text, &note, shown))
        };
        match press {
            Press::Analyse => self.analyse(),
            Press::Example => {
                self.text = EXAMPLES[self.next_example % EXAMPLES.len()].to_string();
                self.next_example += 1;
                self.analyse();
            }
            Press::Clear => self.clear(),
            Press::Nothing => {}
        }
        self.arrange();

        let Some(Ok(rep)) = &self.result else {
            let (line, bad) = match &self.result {
                Some(Err(e)) => (e.as_str(), true),
                _ => (model::HINT, false),
            };
            view::empty(ui, line, bad);
            return;
        };
        view::identity(ui, rep);
        view::tiles(ui, &rep.tiles);
        let clicked = view::weapons(ui, rep, &self.at, self.order);
        let wide = ui.available_width() > 980.0;
        if wide {
            let w = ui.available_width();
            let gap = 12.0;
            let half = ((w - gap) / 2.0).floor();
            let down = egui::Layout::top_down(egui::Align::Min);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(egui::vec2(half, 0.0), down, |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    view::defence(ui, 3, &rep.layers, &rep.defence);
                    view::lines(ui, 4, "capacitor", &rep.capacitor);
                    view::lines(ui, 5, "targeting", &rep.targeting);
                });
                ui.allocate_ui_with_layout(egui::vec2(half, 0.0), down, |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    view::resources(ui, 6, &rep.bars);
                    view::lines(ui, 7, "navigation", &rep.navigation);
                });
            });
        } else {
            view::defence(ui, 3, &rep.layers, &rep.defence);
            view::resources(ui, 4, &rep.bars);
            view::lines(ui, 5, "capacitor", &rep.capacitor);
            view::lines(ui, 6, "navigation", &rep.navigation);
            view::lines(ui, 7, "targeting", &rep.targeting);
        }
        if let Some(c) = clicked {
            self.order.click(c, c.words());
            self.dirty = true;
        }
    }
}
