//! The industry desk: one build or reaction job, priced. `IND RIFTER` opens it.
//!
//! What is on the page: the product and what makes it; the controls (runs, the blueprint's efficiency, the facility and its rig, where it
//! stands, the system whose cost index it pays, which side of the book prices it); six tiles (materials, install cost, revenue, profit,
//! isk an hour, time); the bill of materials with each line priced for the quantity actually bought; and the install cost line by line.
//! The arithmetic is eve's own (`evo-industry`, replayed against eve's code); the prices are Jita 4-4's books and ESI's published adjusted
//! prices and cost indices, none made up: a book that has not come says so, and a line nothing prices says that, and no profit is shown over
//! a gap.
//!
//! One flat job: every material is bought, none is built, and nothing is netted against a hangar. The make-or-buy tree, invention,
//! research and copying, and your own blueprints' levels (which need sign-in), are not here.

pub mod model;
mod view;

use std::collections::HashMap;
use std::sync::Arc;

use egui::{RichText, Ui};
use evo_core::format::num;
use evo_esi::{Book, Prices};
use evo_industry::{JobSpec, Plan, plan, settle};
use evo_market::{DEFAULT_FEE_PROFILE, fees_for};
use evo_sde::industry::Industry;
use evo_sde::{Sde, Type};
use evo_ui::Skin;
use evo_ui::cv::col;
use evo_ui::widgets;

use crate::desk::feed::Feed;
use model::{Controls, HubBook};

/// what the landing page offers to open: things a blueprint builds, from a frigate to a reaction
const POPULAR: [&str; 8] = ["Rifter", "Catalyst", "Drake", "Hulk", "Raven", "Nanite Repair Paste", "Fernite Carbide", "Ceramic Powder"];

/// a book and what the page made of it, kept until the next book arrives
struct Held {
    book: Arc<Book>,
    hub: HubBook,
}

pub struct Desk {
    controls: Controls,
    runs_text: String,
    query: String,
    /// the products found for the last query typed
    found: (String, Vec<u32>),
    held: HashMap<u32, Held>,
    /// ESI's adjusted price of every type, as a map, made once per answer
    adjusted: Option<(Arc<Prices>, HashMap<u32, f64>)>,
    /// the system the controls last resolved to, so that a new one moves "where it stands" once and then leaves it to the person
    system_seen: Option<u32>,
}

impl Default for Desk {
    fn default() -> Desk {
        Desk::new()
    }
}

impl Desk {
    pub fn new() -> Desk {
        Desk {
            controls: Controls::default(),
            runs_text: "1".into(),
            query: String::new(),
            found: (String::new(), Vec::new()),
            held: HashMap::new(),
            adjusted: None,
            system_seen: None,
        }
    }

    /// what is set (for tests)
    pub fn controls(&self) -> &Controls {
        &self.controls
    }

    /// the page of `IND <arg>`; returns the argument of the industry page to open next, when something on it was clicked
    pub fn show(&mut self, ui: &mut Ui, feed: &Feed, arg: &str, animate: bool) -> Option<String> {
        let (sde, ind) = (Sde::get(), Industry::get());
        let arg = arg.trim();
        if arg.is_empty() {
            return self.landing(ui, sde, ind, None);
        }
        let Some(ty) = sde.resolve(arg).copied() else {
            return self.landing(ui, sde, ind, Some(arg));
        };
        if ind.owner_of(ty.id).is_none() {
            return self.not_built(ui, &ty);
        }
        self.job(ui, feed, sde, ind, &ty, animate);
        None
    }

    fn landing(&mut self, ui: &mut Ui, sde: &Sde, ind: &Industry, missed: Option<&str>) -> Option<String> {
        let sk = Skin::get(ui.ctx());
        let t = sk.look.theme;
        let mut open = None;
        ui.spacing_mut().item_spacing.y = 12.0;
        widgets::panel(ui, true, |ui| {
            widgets::section(ui, "industry desk");
            let line = match missed {
                Some(m) => format!("No item called {m:?}. Type a name, or pick one."),
                None => "Pick a product: what it takes to build, what that costs at Jita 4-4, and what it earns, read from ESI.".to_string(),
            };
            ui.label(RichText::new(line).color(col(if missed.is_some() { t.warn } else { t.text_dim })));
            ui.add_space(6.0);
            let resp = widgets::field(ui, egui::Id::unique("ind-search"), &mut self.query, "product name", 320.0);
            if self.found.0 != self.query {
                let ids = model::products(sde, ind, &self.query, 12).into_iter().map(|t| t.id).collect();
                self.found = (self.query.clone(), ids);
            }
            let hits: Vec<&Type> = self.found.1.iter().filter_map(|id| sde.ty(*id)).collect();
            if resp.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && let Some(first) = hits.first()
            {
                open = Some(first.name.to_string());
            }
            ui.add_space(6.0);
            for ty in &hits {
                if widgets::button(ui, ty.name, widgets::Tone::Ghost, false, true).clicked() {
                    open = Some(ty.name.to_string());
                }
            }
            if !self.query.trim().is_empty() && hits.is_empty() {
                ui.label(RichText::new("Nothing with that name is built or reacted from a blueprint.").color(col(t.text_dim)));
            }
        });
        if missed.is_none() || self.query.trim().is_empty() {
            widgets::panel(ui, false, |ui| {
                widgets::section(ui, "often priced");
                ui.horizontal_wrapped(|ui| {
                    for name in POPULAR {
                        if widgets::button(ui, name, widgets::Tone::Plain, false, true).clicked() {
                            open = Some(name.to_string());
                        }
                    }
                });
            });
        }
        open
    }

    fn not_built(&mut self, ui: &mut Ui, ty: &Type) -> Option<String> {
        let sk = Skin::get(ui.ctx());
        let t = sk.look.theme;
        widgets::panel(ui, true, |ui| {
            widgets::section(ui, ty.name);
            ui.label(RichText::new("No blueprint builds or reacts this item, so there is no job to price.").color(col(t.text_dim)));
        });
        None
    }

    /// the book of each type at Jita 4-4, as far as it has come: ask for what is wanted, take what the feed has
    fn read_books(&mut self, feed: &Feed, types: &[u32]) -> (usize, Option<u64>, Option<String>, Vec<u32>) {
        let (mut waiting, mut oldest, mut error) = (Vec::new(), None::<u64>, None);
        let mut came = 0;
        for &t in types {
            let g = feed.book(model::region(), t);
            match &g.data {
                Some(book) => {
                    if !self.held.get(&t).is_some_and(|h| Arc::ptr_eq(&h.book, book)) {
                        let hub = model::hub_book(&book.orders, model::station(), book.truncated);
                        self.held.insert(t, Held { book: book.clone(), hub });
                    }
                    came += 1;
                    oldest = Some(model::older(oldest, book.fetched));
                }
                None => {
                    if g.error.is_none() {
                        waiting.push(t);
                    }
                }
            }
            if error.is_none() {
                error = g.error;
            }
        }
        (came, oldest, error, waiting)
    }

    fn job(&mut self, ui: &mut Ui, feed: &Feed, sde: &Sde, ind: &Industry, ty: &Type, animate: bool) {
        let ctx = ui.ctx().clone();
        let fees = fees_for(&DEFAULT_FEE_PROFILE);
        let now = feed.now();
        let Some(owner) = ind.owner_of(ty.id) else { return };
        let (activity, product_group) = (owner.activity, Some(ty.group));
        self.controls.fit(activity, product_group, sde, ind);

        // the system whose index the job pays: a new one moves "where it stands" to its own, once
        let system = sde.find_system(&self.controls.system);
        if let Some(s) = system
            && self.system_seen != Some(s.id)
        {
            self.system_seen = Some(s.id);
            if let Some(sec) = s.security {
                self.controls.sec = model::sec_of(sec);
            }
        }
        let systems = feed.systems();
        let prices = feed.prices();
        let indexed = systems.data.as_deref().zip(system).and_then(|(d, s)| model::index_of(d, s.id, activity));
        let (index, index_note) = match (indexed, &systems.data, system) {
            (Some(i), ..) => (i, "read from ESI".to_string()),
            (None, Some(_), Some(_)) => (model::DEFAULT_INDEX, "no index there: 3% assumed".to_string()),
            (None, None, _) if systems.error.is_some() => (model::DEFAULT_INDEX, "ESI did not answer: 3% assumed".to_string()),
            (None, None, _) => (model::DEFAULT_INDEX, "waiting for ESI: 3% assumed".to_string()),
            (None, Some(_), None) => (model::DEFAULT_INDEX, "3% assumed".to_string()),
        };

        let spec = |c: &Controls| JobSpec {
            product: ty.id,
            runs: f64::from(c.runs),
            me: f64::from(c.me),
            te: f64::from(c.te),
            structure: c.facility(),
            rig: c.rig,
            sec: c.sec,
            system_cost_index: index,
            side: c.side,
        };
        let Some(plan0) = plan(sde, ind, spec(&self.controls)) else { return };
        let mut types = plan0.types();
        types.sort_unstable();
        types.dedup();
        let (came, oldest, error, waiting) = self.read_books(feed, &types);

        if let Some(p) = &prices.data
            && !self.adjusted.as_ref().is_some_and(|(have, _)| Arc::ptr_eq(have, p))
        {
            self.adjusted = Some((p.clone(), model::adjusted(p)));
        }

        // the controls panel changes what is set; the page then draws from what is set now
        let mut runs_text = std::mem::take(&mut self.runs_text);
        if runs_text.is_empty() && !ui.memory(|m| m.has_focus(egui::Id::unique("ind-runs"))) {
            runs_text = self.controls.runs.to_string();
        }
        let status = view::Status {
            books_in: came,
            books_total: types.len(),
            fetched: oldest,
            prices_fetched: prices.data.as_ref().map(|p| p.fetched),
            error: error.clone().or(prices.error.clone()),
            quiet_until: feed.blocked_until(),
        };
        if animate {
            let wake = feed.next_due().map(|d| d.saturating_sub(now).max(1)).unwrap_or(1).min(1);
            ctx.request_repaint_after(std::time::Duration::from_secs(wake));
        }

        ui.spacing_mut().item_spacing.y = 12.0;
        widgets::panel(ui, true, |ui| view::header(ui, ty, sde, view::Made { activity, blueprint: owner.blueprint.id, per_run: owner.per_run }, &status, now));

        let rigs = model::rigs_for(ind, sde, self.controls.facility(), activity, product_group);
        let cheapest: Vec<(String, f64)> = systems
            .data
            .as_deref()
            .map(|d| model::cheapest(d, activity, 5).into_iter().filter_map(|(id, i)| sde.system(id).map(|s| (s.name.to_string(), i))).collect())
            .unwrap_or_default();
        let know = view::Know {
            activity,
            structures: evo_industry::job::structures_for(activity).collect(),
            rigs,
            system: system.map(|s| (s.name, s.security)),
            index,
            index_note,
            cheapest,
            max_runs: owner.blueprint.max_runs,
        };
        let mut changed = view::Changed::default();
        widgets::panel(ui, false, |ui| {
            widgets::head(ui, widgets::Head { n: Some(1), title: "job", ..widgets::Head::default() });
            changed = view::controls(ui, &mut self.controls, &mut runs_text, &know);
        });
        self.runs_text = runs_text;
        if let Some(name) = changed.system {
            self.controls.system = name;
        }
        if changed.any {
            // what was just set decides what the rest of the page says, this frame
            self.controls.fit(activity, product_group, sde, ind);
            ctx.request_repaint();
        }

        let plan1 = plan(sde, ind, spec(&self.controls)).unwrap_or(plan0);
        let adjusted = self.adjusted.as_ref().map(|(_, m)| m);
        let empty = HashMap::new();
        let priced = model::pricing(types.iter().filter_map(|t| self.held.get(t).map(|h| (*t, &h.hub))));
        let mut job = settle(&plan1, &priced, adjusted.unwrap_or(&empty), &fees);
        // a job priced with no adjusted prices would show a profit that forgot its install cost: not shown until they are in
        let have_adjusted = adjusted.is_some();
        job.complete &= have_adjusted;
        if !have_adjusted {
            job.per_hour = None;
        }
        let is_waiting = |t: u32| waiting.contains(&t);
        let rows = model::rows(sde, &plan1, &job, &is_waiting);
        let waiting_lines = rows.iter().filter(|r| r.waiting).count();
        let unpriced = rows.iter().filter(|r| r.unit.is_none() && !r.waiting).count();
        let depth_isk: f64 = rows.iter().map(|r| r.unit.zip(r.touch).map_or(0.0, |(u, t)| if t > 0.0 { (u - t) * r.quantity } else { 0.0 })).sum();
        let facility = self.controls.facility();
        widgets::panel(ui, false, |ui| {
            view::kpis(
                ui,
                &view::Tiles {
                    job: &job,
                    complete: job.complete,
                    waiting: waiting_lines,
                    unpriced,
                    lines: rows.len(),
                    depth_isk,
                    activity,
                    me: self.controls.me,
                    te: self.controls.te,
                    facility: facility.name,
                    side: self.controls.side,
                },
            );
        });
        widgets::panel(ui, false, |ui| {
            widgets::head(
                ui,
                widgets::Head {
                    n: Some(2),
                    title: "bill of materials",
                    note: &format!(
                        "{} run{} → {} unit{}",
                        num(Some(f64::from(self.controls.runs))),
                        if self.controls.runs == 1 { "" } else { "s" },
                        num(Some(plan1.output)),
                        if plan1.output == 1.0 { "" } else { "s" }
                    ),
                    count: Some(rows.len()),
                    ..widgets::Head::default()
                },
            );
            view::bom(ui, &rows);
            view::note(ui, &price_note(&plan1, self.controls.side));
        });
        let wide = ui.available_width() >= 900.0;
        let (install, notes) = (
            |ui: &mut Ui| {
                widgets::panel(ui, false, |ui| {
                    widgets::head(ui, widgets::Head { n: Some(3), title: "install cost", ..widgets::Head::default() });
                    view::install(ui, &job, facility, activity);
                });
            },
            |ui: &mut Ui| {
                widgets::panel(ui, false, |ui| {
                    widgets::head(ui, widgets::Head { n: Some(4), title: "what this is", ..widgets::Head::default() });
                    view::note(
                        ui,
                        "One flat job: every material is bought at Jita 4-4 and none is built, nothing is netted against a hangar. The make-or-buy tree, invention, research and copying are on the web for now.",
                    );
                    view::note(
                        ui,
                        "The blueprint's ME and TE are the ones you set; your own blueprints' levels and your skills come with sign-in. Fees are a maxed trader's at neutral standings (Accounting V, Broker Relations V).",
                    );
                    view::note(
                        ui,
                        "The install cost is taken from ESI's adjusted prices and the system's cost index; the structure bonus, the SCC surcharge and the facility tax fall as the game charges them.",
                    );
                });
            },
        );
        if wide {
            ui.columns(2, |c| {
                install(&mut c[0]);
                notes(&mut c[1]);
            });
        } else {
            install(ui);
            notes(ui);
        }
    }
}

/// how the books are read, in words, for the side priced
fn price_note(plan: &Plan<'_>, side: evo_industry::PriceSide) -> String {
    let how = match side {
        evo_industry::PriceSide::Buy => {
            "Placed bids for the materials (broker fee on what is laid out); the product dumps into the bids, walked for the quantity, sales tax only."
        }
        evo_industry::PriceSide::Sell => {
            "The materials are taken from the asks, walked for the quantity bought, no fee; the product is a listed ask, sales tax and broker fee."
        }
    };
    format!(
        "{how} A + marks a price the quantity pushed up, a ! a book too thin to fill the line (point at the row). The facility takes {}% off the materials on top of the blueprint's ME, and each line is rounded up.",
        model::trim_pct(plan.material_mult)
    )
}
