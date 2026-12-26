//! What the industry desk reads and decides, with no window, no network and no clock: the controls and what they may be, the Jita book of
//! each material turned into the price maps `evo-industry` quotes from, the cost indices by system, and the rows the bill of materials draws.
//!
//! The pricing rules are the web page's (`features/industry/pricing.ts`): Jita 4-4 only (a Forge-wide book would let the perimeter set the
//! price), the touch of each side from the station's own orders, the levels from every order of the station, and a book clipped by the
//! ten-page cap is not walked (its levels would end early and read every unit past them as short): it prices at the touch.

use std::collections::HashMap;

use evo_esi::{IndustrySystems, MarketOrder, Prices};
use evo_industry::{BookLevels, DEFAULT_FACILITY_TAX, Job, JobLine, Plan, PriceSide, Pricing, STRUCTURES, Sec, Structure};
use evo_market::{Order, Resting, book_best_or_null, to_book};
use evo_sde::hubs::HUBS;
use evo_sde::industry::{Activity, Industry, Rig};
use evo_sde::{Sde, Type};

/// the one hub the page prices at: Jita 4-4
pub const HUB: usize = 0;

/// what the page assumes for a system cost index when none is read: 3 %
pub const DEFAULT_INDEX: f64 = 0.03;

/// the structure the page starts on for manufacturing, and the one this desk starts on for reactions
const START_MANUFACTURING: &str = "raitaru";
const START_REACTION: &str = "athanor";

/// what the person set
#[derive(Clone, Debug, PartialEq)]
pub struct Controls {
    pub runs: u32,
    /// material efficiency of the blueprint, 0 to 10
    pub me: u8,
    /// time efficiency of the blueprint, 0 to 20 in steps of two
    pub te: u8,
    pub structure: &'static str,
    pub rig: Option<u32>,
    pub sec: Sec,
    pub side: PriceSide,
    /// the name of the system whose cost index the job pays
    pub system: String,
}

impl Default for Controls {
    /// the page's own start: one run at ME 10 and TE 20 in a Raitaru in high-sec, priced off the bids
    fn default() -> Controls {
        Controls { runs: 1, me: 10, te: 20, structure: START_MANUFACTURING, rig: None, sec: Sec::High, side: PriceSide::Buy, system: "Jita".into() }
    }
}

pub fn structure(id: &str) -> &'static Structure {
    STRUCTURES.iter().find(|s| s.id == id).unwrap_or(&STRUCTURES[0])
}

/// the rigs a structure takes for this work that bonus this product: a rig that does not reach the product's group changes nothing for it,
/// so it is not offered
pub fn rigs_for<'a>(ind: &'a Industry, sde: &Sde, s: &Structure, activity: Activity, product_group: Option<u32>) -> Vec<&'a Rig> {
    let Some(pg) = product_group else { return Vec::new() };
    ind.rigs_for(s.set, activity.id()).filter(|r| sde.ty(r.type_id).is_some_and(|t| ind.rig_reaches(t.group, pg))).collect()
}

impl Controls {
    pub fn facility(&self) -> &'static Structure {
        structure(self.structure)
    }

    /// what cannot mean anything for this product is moved to what can: a structure that cannot do this work becomes the one the page
    /// would start on, a rig that does not fit it or does not reach the product is taken off, the runs are at least one
    pub fn fit(&mut self, activity: Activity, product_group: Option<u32>, sde: &Sde, ind: &Industry) {
        self.runs = self.runs.max(1);
        self.me = self.me.min(10);
        self.te = (self.te.min(20) / 2) * 2;
        if !self.facility().serves(activity) {
            self.structure = if activity == Activity::Reaction { START_REACTION } else { START_MANUFACTURING };
        }
        let s = self.facility();
        if let Some(id) = self.rig
            && !rigs_for(ind, sde, s, activity, product_group).iter().any(|r| r.type_id == id)
        {
            self.rig = None;
        }
    }
}

/// where a system stands, by its true security status: high-sec from 0.45 (what the game shows as 0.5), low-sec above zero
pub fn sec_of(security: f64) -> Sec {
    if security >= 0.45 {
        Sec::High
    } else if security > 0.0 {
        Sec::Low
    } else {
        Sec::Null
    }
}

/// the products a blueprint builds or reacts that match what was typed: names that start with it first, as the type search orders them
pub fn products<'a>(sde: &'a Sde, ind: &Industry, q: &str, n: usize) -> Vec<&'a Type> {
    let mut found: Vec<&Type> = sde.search(q, 300).into_iter().filter(|t| ind.owner_of(t.id).is_some()).collect();
    found.truncate(n);
    found
}

/// one type's book at Jita 4-4: the best price on each side and the levels, each only when there is something to say
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HubBook {
    pub sell: Option<f64>,
    pub buy: Option<f64>,
    pub levels: Option<BookLevels>,
}

/// `orders` is the region's whole book; `station` confines it to the hub; `truncated` is a book longer than the pages read
pub fn hub_book(orders: &[MarketOrder], station: u64, truncated: bool) -> HubBook {
    let at = i64::try_from(station).unwrap_or(i64::MAX);
    let plain: Vec<Order> =
        orders.iter().map(|o| Order { is_buy_order: o.is_buy_order, price: o.price, location_id: i64::try_from(o.location_id).ok() }).collect();
    let best = book_best_or_null(&plain, Some(at));
    let rows: Vec<Resting> = orders
        .iter()
        .map(|o| Resting {
            is_buy_order: o.is_buy_order,
            price: o.price,
            volume_remain: o.volume_remain as f64,
            location_id: i64::try_from(o.location_id).unwrap_or(i64::MAX),
        })
        .collect();
    let b = to_book(&rows, Some(at));
    // an empty side is "no orders", not a free price
    let levels = (!truncated && !(b.sells.is_empty() && b.buys.is_empty())).then_some(BookLevels { asks: b.sells, bids: b.buys });
    HubBook { sell: best.sell.filter(|p| *p > 0.0), buy: best.buy.filter(|p| *p > 0.0), levels }
}

/// the price maps `evo-industry` quotes from, out of the books that have arrived
pub fn pricing<'a>(books: impl IntoIterator<Item = (u32, &'a HubBook)>) -> Pricing {
    let mut p = Pricing::default();
    for (t, b) in books {
        if let Some(s) = b.sell {
            p.sell.insert(t, s);
        }
        if let Some(s) = b.buy {
            p.buy.insert(t, s);
        }
        if let Some(l) = &b.levels {
            p.books.insert(t, l.clone());
        }
    }
    p
}

/// the adjusted price of each type that has one: what the install cost of a job is taken from
pub fn adjusted(prices: &Prices) -> HashMap<u32, f64> {
    prices.rows.iter().filter_map(|r| r.adjusted.map(|a| (r.type_id, a))).collect()
}

/// the cost index of `activity` in a system, as a fraction
pub fn index_of(systems: &IndustrySystems, system: u32, activity: Activity) -> Option<f64> {
    systems.systems.iter().find(|s| s.system_id == system).and_then(|s| s.index(activity.id()))
}

/// the systems where `activity` costs least right now, cheapest first
pub fn cheapest(systems: &IndustrySystems, activity: Activity, n: usize) -> Vec<(u32, f64)> {
    let mut all: Vec<(u32, f64)> = systems.systems.iter().filter_map(|s| s.index(activity.id()).filter(|i| i.is_finite()).map(|i| (s.system_id, i))).collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    all.truncate(n);
    all
}

/// the older of the oldest book so far and the next one
pub fn older(oldest: Option<u64>, fetched: u64) -> u64 {
    oldest.map_or(fetched, |o| o.min(fetched))
}

/// how a line's price compares with the best price: the page's `depthNote`
pub fn depth_note(unit: f64, touch: f64, short: f64) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if touch > 0.0 {
        let slip = (unit - touch) / touch;
        if slip >= 0.0005 {
            parts.push(format!("+{:.1}% over the best price: the order walks the book", slip * 100.0));
        }
    }
    if short > 0.0 {
        parts.push(format!("the book is {} units short: priced at its worst level, the real cost is higher", evo_core::format::num(Some(short))));
    }
    (!parts.is_empty()).then(|| parts.join("  ·  "))
}

/// one row of the bill of materials
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub type_id: u32,
    pub per_run: u32,
    pub quantity: f64,
    /// what each unit comes to once the quantity is bought; `None` while the book is not in, or when nothing prices it (a zero touch is no quote)
    pub unit: Option<f64>,
    pub touch: Option<f64>,
    pub short: f64,
    pub cost: f64,
    /// the book of this material has not arrived (nor failed)
    pub waiting: bool,
    pub note: Option<String>,
}

/// the bill of materials, one row per material in the blueprint's order. `waiting` says which types have no book yet.
pub fn rows(sde: &Sde, plan: &Plan<'_>, job: &Job, waiting: &dyn Fn(u32) -> bool) -> Vec<Row> {
    plan.needs
        .iter()
        .zip(&job.lines)
        .map(|(n, l): (_, &JobLine)| {
            let name = sde.ty(n.type_id).map_or_else(|| format!("type {}", n.type_id), |t| t.name.to_string());
            let q = l.quote;
            let note = q.and_then(|q| depth_note(q.unit, q.touch, q.short));
            Row {
                name,
                type_id: n.type_id,
                per_run: n.per_run,
                quantity: n.quantity,
                unit: q.map(|q| q.unit),
                touch: q.map(|q| q.touch),
                short: q.map_or(0.0, |q| q.short),
                cost: l.cost,
                waiting: q.is_none() && waiting(n.type_id),
                note,
            }
        })
        .collect()
}

/// a number as the game words it: one decimal at most, no trailing zero
pub fn trim(x: f64) -> String {
    let s = format!("{x:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_string)
}

/// what a multiplier takes off, as a percent
pub fn trim_pct(mult: f64) -> String {
    trim((1.0 - mult) * 100.0)
}

/// the station the hub's book is read at
pub fn station() -> u64 {
    HUBS[HUB].station_id
}

pub fn region() -> u32 {
    HUBS[HUB].region_id
}

/// the facility tax an NPC station charges (a quarter of a percent), as a percent
pub fn npc_tax() -> f64 {
    DEFAULT_FACILITY_TAX * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(id: u64, buy: bool, price: f64, units: u64, at: u64) -> MarketOrder {
        MarketOrder {
            order_id: id,
            type_id: 34,
            location_id: at,
            system_id: None,
            price,
            volume_remain: units,
            volume_total: units,
            min_volume: 1,
            is_buy_order: buy,
            duration: 90,
            issued: "2026-12-20T10:00:00Z".into(),
            range: "region".into(),
        }
    }

    const JITA: u64 = 60003760;

    #[test]
    fn a_hub_book_is_the_stations_own_and_levels_pool_by_price() {
        let orders = vec![
            order(1, false, 5.0, 10, JITA),
            order(2, false, 5.0, 5, JITA),
            order(3, false, 6.0, 7, JITA),
            order(4, true, 4.0, 3, JITA),
            // another station of the region: neither the touch nor a level
            order(5, false, 1.0, 100, 60008494),
            order(6, true, 9.0, 100, 60008494),
        ];
        let b = hub_book(&orders, JITA, false);
        assert_eq!((b.sell, b.buy), (Some(5.0), Some(4.0)));
        let l = b.levels.unwrap();
        assert_eq!(l.asks.iter().map(|x| (x.p, x.v)).collect::<Vec<_>>(), [(5.0, 15.0), (6.0, 7.0)]);
        assert_eq!(l.bids.iter().map(|x| (x.p, x.v)).collect::<Vec<_>>(), [(4.0, 3.0)]);
    }

    #[test]
    fn a_clipped_book_is_priced_at_the_touch_and_an_empty_side_is_no_price() {
        let orders = vec![order(1, false, 5.0, 10, JITA)];
        let b = hub_book(&orders, JITA, true);
        assert_eq!((b.sell, b.buy, b.levels.clone()), (Some(5.0), None, None), "clipped: no levels; no bids: no bid price, not a free one");
        let none = hub_book(&[order(1, false, 5.0, 10, 60008494)], JITA, false);
        assert_eq!(none, HubBook::default(), "nothing at the station says nothing");
        let free = hub_book(&[order(1, false, 0.0, 10, JITA), order(2, true, 0.0, 10, JITA)], JITA, false);
        assert_eq!((free.sell, free.buy), (None, None), "a zero is no price");
        let p = pricing([(34, &b)]);
        assert_eq!((p.sell.get(&34), p.buy.get(&34), p.books.contains_key(&34)), (Some(&5.0), None, false));
    }

    #[test]
    fn where_a_system_stands_follows_its_true_security() {
        assert_eq!([0.95, 0.5, 0.45].map(sec_of), [Sec::High; 3]);
        assert_eq!([0.449, 0.3, 0.05].map(sec_of), [Sec::Low; 3]);
        assert_eq!([0.0, -0.3, -1.0].map(sec_of), [Sec::Null; 3]);
    }

    #[test]
    fn the_controls_are_kept_to_what_the_product_can_use() {
        let (sde, ind) = (Sde::get(), Industry::get());
        // a reaction product moves a Raitaru to the refinery, and a rig of the wrong kind comes off
        let rx = ind.blueprints().iter().find_map(|b| b.product(Activity::Reaction).map(|l| l.type_id)).unwrap();
        let group = sde.ty(rx).map(|t| t.group);
        let mut c = Controls { structure: "raitaru", rig: Some(37164), runs: 0, me: 99, te: 13, ..Controls::default() };
        c.fit(Activity::Reaction, group, sde, ind);
        assert_eq!((c.structure, c.rig, c.runs, c.me, c.te), ("athanor", None, 1, 10, 12));
        // and back: manufacturing keeps a Raitaru, and an NPC station does either
        let mut c = Controls { structure: "athanor", ..Controls::default() };
        c.fit(Activity::Manufacturing, None, sde, ind);
        assert_eq!(c.structure, "raitaru");
        let mut c = Controls { structure: "npc", ..Controls::default() };
        c.fit(Activity::Reaction, group, sde, ind);
        assert_eq!(c.structure, "npc");
    }

    #[test]
    fn a_rig_is_offered_only_where_it_reaches_the_product() {
        let (sde, ind) = (Sde::get(), Industry::get());
        let rifter = sde.resolve("Rifter").unwrap();
        let s = structure("raitaru");
        let offered = rigs_for(ind, sde, s, Activity::Manufacturing, sde.ty(rifter.id).map(|t| t.group));
        assert!(!offered.is_empty() && offered.len() < 50, "some, not all of the {} M-set rigs", ind.rigs_for("M", "manufacturing").count());
        assert!(offered.iter().all(|r| r.set == "M" && r.category == "manufacturing"));
        let mut c = Controls { rig: Some(offered[0].type_id), ..Controls::default() };
        c.fit(Activity::Manufacturing, sde.ty(rifter.id).map(|t| t.group), sde, ind);
        assert_eq!(c.rig, Some(offered[0].type_id), "a rig that reaches it stays");
        assert!(rigs_for(ind, sde, s, Activity::Manufacturing, None).is_empty());
    }

    #[test]
    fn the_cheapest_systems_come_cheapest_first_and_skip_those_with_no_index() {
        use evo_esi::SystemIndices;
        let sys = |id: u32, m: Option<f64>| SystemIndices { system_id: id, indices: m.map(|i| ("manufacturing".to_string(), i)).into_iter().collect() };
        let s = IndustrySystems {
            systems: vec![sys(3, Some(0.05)), sys(1, Some(0.01)), sys(4, None), sys(2, Some(0.01)), sys(5, Some(0.2)), sys(6, Some(f64::INFINITY))],
            fetched: 0,
            expires: 0,
        };
        assert_eq!(cheapest(&s, Activity::Manufacturing, 3), [(1, 0.01), (2, 0.01), (3, 0.05)], "ties by id");
        assert_eq!(cheapest(&s, Activity::Manufacturing, 9).len(), 4, "no index and an index of infinity are not offered");
        assert_eq!(index_of(&s, 5, Activity::Manufacturing), Some(0.2));
        assert_eq!(index_of(&s, 4, Activity::Manufacturing), None);
        assert_eq!(index_of(&s, 9, Activity::Manufacturing), None);
        assert!(cheapest(&s, Activity::Reaction, 3).is_empty());
    }

    #[test]
    fn numbers_are_worded_as_the_game_words_them() {
        assert_eq!([trim(2.0), trim(2.4), trim(0.0), trim(3.74)], ["2", "2.4", "0", "3.7"]);
        assert_eq!([trim_pct(1.0), trim_pct(0.99), trim_pct(0.9505)], ["0", "1", "4.9"]);
    }

    #[test]
    fn the_depth_note_says_what_the_quantity_did() {
        assert_eq!(depth_note(5.0, 5.0, 0.0), None);
        assert_eq!(depth_note(5.0004, 5.0, 0.0), None, "under a twentieth of a percent is nothing");
        assert!(depth_note(5.5, 5.0, 0.0).unwrap().starts_with("+10.0% over the best price"));
        assert!(depth_note(5.0, 5.0, 1200.0).unwrap().contains("1,200 units short"));
        assert_eq!(depth_note(5.0, 0.0, 0.0), None, "no touch, no comparison");
    }

    #[test]
    fn a_line_waits_only_while_it_has_no_quote_and_its_book_is_not_in() {
        use evo_industry::{JobSpec, PriceSide, plan, settle};
        let (sde, ind) = (Sde::get(), Industry::get());
        let rifter = sde.resolve("Rifter").unwrap();
        let spec = JobSpec {
            product: rifter.id,
            runs: 1.0,
            me: 10.0,
            te: 20.0,
            structure: structure("raitaru"),
            rig: None,
            sec: Sec::High,
            system_cost_index: 0.03,
            side: PriceSide::Buy,
        };
        let plan = plan(sde, ind, spec).unwrap();
        let tritanium = plan.needs[0].type_id;
        let priced = pricing([(tritanium, &HubBook { sell: Some(5.0), buy: Some(4.0), levels: None })]);
        let fees = evo_market::fees_for(&evo_market::DEFAULT_FEE_PROFILE);
        let job = settle(&plan, &priced, &HashMap::new(), &fees);
        let all_waiting = |_: u32| true;
        let table = rows(sde, &plan, &job, &all_waiting);
        assert_eq!(table.len(), plan.needs.len());
        assert!(table[0].unit.is_some() && !table[0].waiting, "a quoted line is not waiting, whatever the books say");
        assert!(table[1..].iter().all(|r| r.unit.is_none() && r.waiting), "an unquoted line whose book is not in waits");
        let mut zero = priced.clone();
        zero.sell.insert(tritanium, 0.0);
        zero.buy.insert(tritanium, 0.0);
        let free = settle(&plan, &zero, &HashMap::new(), &fees);
        assert_eq!(rows(sde, &plan, &free, &all_waiting)[0].unit, None, "a unit that costs nothing is no price");
        let none_waiting = |_: u32| false;
        assert!(rows(sde, &plan, &job, &none_waiting).iter().all(|r| !r.waiting), "a book that failed is not waited for");
        assert_eq!(table[0].name, "Tritanium");
        assert_eq!(table[0].quantity, plan.needs[0].quantity);
    }

    #[test]
    fn the_age_of_the_books_is_that_of_the_oldest() {
        assert_eq!([older(None, 7), older(Some(5), 7), older(Some(9), 7)], [7, 5, 7]);
    }

    #[test]
    fn a_depth_note_appears_from_a_twentieth_of_a_percent() {
        assert!(depth_note(5.0 * 1.001, 5.0, 0.0).is_some(), "0.1% is over the line");
        assert!(depth_note(5.0 * 1.003, 5.0, 0.0).unwrap().starts_with("+0.3% over"));
    }

    #[test]
    fn what_the_landing_offers_is_all_built_and_spelled_as_the_game_spells_it() {
        let (sde, ind) = (Sde::get(), Industry::get());
        for name in super::super::POPULAR {
            let t = sde.resolve(name).unwrap_or_else(|| panic!("{name} is no item"));
            assert_eq!(t.name, name, "{name} is spelled as the game spells it");
            assert!(ind.owner_of(t.id).is_some(), "{name} is built or reacted from a blueprint");
        }
    }

    #[test]
    fn the_product_search_offers_only_what_a_blueprint_makes() {
        let (sde, ind) = (Sde::get(), Industry::get());
        let found = products(sde, ind, "rifter", 12);
        assert!(found.iter().any(|t| t.name == "Rifter"));
        assert!(found.iter().all(|t| ind.owner_of(t.id).is_some()));
        assert!(products(sde, ind, "x", 12).is_empty(), "one letter is too few");
        assert_eq!(products(sde, ind, "ra", 3).len(), 3, "the list is cut at the cap");
        let trit = products(sde, ind, "Tritanium", 12);
        assert!(!trit.iter().any(|t| t.name == "Tritanium"), "nothing builds Tritanium itself, though some things made of it are built");
        assert!(trit.iter().all(|t| ind.owner_of(t.id).is_some()));
    }
}
