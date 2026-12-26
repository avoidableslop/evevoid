//! One build job, priced: the way `features/industry/index.tsx` puts `formulas.ts`, `rigs.ts` and `depth-price.ts` together when the
//! calculator is not asked to expand. `plan` says what the job needs (so the desk knows which prices to fetch); `settle` prices it once
//! the book levels are in hand and re-prices as the quantities change, so editing runs never refetches.
//!
//! What it is not: the make-or-buy tree (every intermediate bought), the hangar, invention and research, the multi-target plan.

use std::collections::HashMap;

use evo_market::{Fees, purchase_cost, sale_proceeds};
use evo_sde::Sde;
use evo_sde::industry::{Activity, Industry, Owner, Rig};

use crate::formulas::{JobCost, JobOpts, STRUCTURES, Sec, Structure, adjusted_material_quantity, job_cost, job_material_quantity, job_time_seconds, sec_mult};
use crate::quote::{PriceRole, PriceSide, Pricing, UnitQuote, quote_from};

/// the structure the page starts on for an activity: an NPC station can do both
pub fn default_structure() -> &'static Structure {
    &STRUCTURES[0]
}

/// the structures that can take `activity` (`kind === "any" || kind === activity`)
pub fn structures_for(activity: Activity) -> impl Iterator<Item = &'static Structure> {
    STRUCTURES.iter().filter(move |s| s.serves(activity))
}

/// the multipliers that facility and rig put on materials and time, each at least one hundredth. The structure's own bonus counts only for
/// what it is built for; a rig counts only when its group reaches the product's group; the rig's percent is scaled by where it stands.
pub fn facility_mult(
    ind: &Industry,
    structure: &Structure,
    rig: Option<(&Rig, Option<u32>)>,
    sec: Sec,
    product_group: Option<u32>,
    activity: Activity,
) -> (f64, f64) {
    let scale = sec_mult(activity, sec);
    let in_role = structure.serves(activity);
    let mut me = 1.0 - (if in_role { structure.material } else { 0.0 }) / 100.0;
    let mut te = 1.0 - (if in_role { structure.time } else { 0.0 }) / 100.0;
    // the rig counts only when its group reaches the product's group; an unknown group is the safe underestimate
    let reached = rig.filter(|(_, rig_group)| matches!((rig_group, product_group), (Some(rg), Some(pg)) if ind.rig_reaches(*rg, pg)));
    if let Some((rig, _)) = reached {
        if rig.material_bonus != 0.0 {
            me *= 1.0 - (rig.material_bonus * scale) / 100.0;
        }
        if rig.time_bonus != 0.0 {
            te *= 1.0 - (rig.time_bonus * scale) / 100.0;
        }
    }
    (me.max(0.01), te.max(0.01))
}

/// what is asked of one job
#[derive(Clone, Copy, Debug)]
pub struct JobSpec<'a> {
    pub product: u32,
    pub runs: f64,
    /// material efficiency of the blueprint, percent (a reaction has none)
    pub me: f64,
    /// time efficiency of the blueprint, percent (a reaction has none)
    pub te: f64,
    pub structure: &'a Structure,
    /// type id of the rig fitted, if any
    pub rig: Option<u32>,
    pub sec: Sec,
    /// the system cost index of the activity there, as a fraction (0.03 is 3 %)
    pub system_cost_index: f64,
    pub side: PriceSide,
}

/// one material the job needs
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Need {
    pub type_id: u32,
    /// the blueprint's own quantity for one run, before any bonus
    pub per_run: u32,
    /// what the whole job needs
    pub quantity: f64,
}

/// everything about a job that needs no price
#[derive(Clone, Debug)]
pub struct Plan<'a> {
    pub spec: JobSpec<'a>,
    pub owner: Owner<'a>,
    pub product_group: Option<u32>,
    pub material_mult: f64,
    pub time_mult: f64,
    pub needs: Vec<Need>,
    pub time_seconds: f64,
    /// units of the product the whole job makes
    pub output: f64,
}

impl Plan<'_> {
    pub fn activity(&self) -> Activity {
        self.owner.activity
    }

    /// every type the job reads a price for, the product last
    pub fn types(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.needs.iter().map(|n| n.type_id).collect();
        v.push(self.spec.product);
        v
    }
}

/// what a job needs and takes; `None` when nothing builds or reacts the product
pub fn plan<'a>(sde: &Sde, ind: &'a Industry, spec: JobSpec<'a>) -> Option<Plan<'a>> {
    let owner = ind.owner_of(spec.product)?;
    let activity = owner.activity;
    let product_group = sde.ty(spec.product).map(|t| t.group);
    let rig = spec.rig.and_then(|id| ind.rig(id)).map(|r| (r, sde.ty(r.type_id).map(|t| t.group)));
    let (me_mult, te_mult) = facility_mult(ind, spec.structure, rig, spec.sec, product_group, activity);
    let blueprint_me = if activity == Activity::Reaction { 0.0 } else { spec.me };
    let needs = owner
        .blueprint
        .materials(activity)
        .map(|l| Need {
            type_id: l.type_id,
            per_run: l.quantity,
            quantity: job_material_quantity(adjusted_material_quantity(f64::from(l.quantity), blueprint_me, 1.0 - me_mult), spec.runs, spec.runs),
        })
        .collect();
    let blueprint_te = if activity == Activity::Reaction { 0.0 } else { spec.te };
    let time_seconds = job_time_seconds(f64::from(owner.blueprint.base_seconds(activity)), spec.runs, blueprint_te, 1.0 - te_mult, activity);
    // `(prod[2] || 1) * runs`
    let output = f64::from(owner.per_run) * spec.runs;
    Some(Plan { spec, owner, product_group, material_mult: me_mult, time_mult: te_mult, needs, time_seconds, output })
}

/// a material line, priced
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JobLine {
    pub type_id: u32,
    pub quantity: f64,
    /// what the book says each unit costs for this quantity; `None` when nothing prices it
    pub quote: Option<UnitQuote>,
    /// isk for the line (zero when unpriced)
    pub cost: f64,
}

/// a job priced
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub lines: Vec<JobLine>,
    pub product_quote: Option<UnitQuote>,
    pub time_seconds: f64,
    /// estimated item value: the adjusted prices of the blueprint's own quantities, over all runs
    pub eiv: f64,
    /// materials with no adjusted price, which the estimate counts as zero
    pub eiv_gap: usize,
    /// the install cost; `None` when there is nothing to base it on
    pub install: Option<JobCost>,
    pub material_cost: f64,
    pub output: f64,
    /// isk from selling the output after the fees of the side priced
    pub revenue: f64,
    /// isk spent: materials with their fees, and the install cost
    pub cost: f64,
    pub profit: f64,
    /// every line and the product have a price, so the profit is a figure and not a floor
    pub complete: bool,
    pub per_hour: Option<f64>,
}

/// price a planned job. `adjusted` is ESI's adjusted price by type (the base of the install cost).
pub fn settle(plan: &Plan<'_>, pricing: &Pricing, adjusted: &HashMap<u32, f64>, fees: &Fees) -> Job {
    let side = plan.spec.side;
    let activity = plan.activity();
    let product_quote = quote_from(pricing, side, PriceRole::Get, plan.spec.product, plan.output);
    let lines: Vec<JobLine> = plan
        .needs
        .iter()
        .map(|n| {
            // a quantity under one still moves a unit
            let bought = 1.0f64.max(n.quantity);
            let quote = quote_from(pricing, side, PriceRole::Pay, n.type_id, bought);
            JobLine { type_id: n.type_id, quantity: n.quantity, quote, cost: quote.map_or(0.0, |q| q.unit) * n.quantity }
        })
        .collect();
    let eiv = plan.needs.iter().fold(0.0, |a, n| a + adjusted.get(&n.type_id).copied().unwrap_or(0.0) * f64::from(n.per_run) * plan.spec.runs);
    let eiv_gap = plan.needs.iter().filter(|n| !adjusted.contains_key(&n.type_id)).count();
    let install = (eiv > 0.0 && !lines.is_empty()).then(|| {
        job_cost(
            eiv,
            plan.spec.system_cost_index,
            activity.id(),
            JobOpts { structure_role_bonus_pct: Some(plan.spec.structure.cost), facility_tax_pct: Some(plan.spec.structure.tax), is_alpha: false },
        )
    });
    let material_cost = lines.iter().fold(0.0, |a, l| a + l.cost);
    let revenue = sale_proceeds(product_quote.map_or(0.0, |q| q.unit) * plan.output, fees, side == PriceSide::Sell);
    let cost = purchase_cost(material_cost, fees, side == PriceSide::Buy) + install.map_or(0.0, |j| j.total_job_cost);
    let profit = revenue - cost;
    // `!l.unit`: no quote, a zero or a NaN
    let unpriced = lines.iter().any(|l| !l.quote.is_some_and(|q| q.unit != 0.0 && !q.unit.is_nan()));
    let complete = !lines.is_empty() && !unpriced && product_quote.is_some();
    let per_hour = (complete && plan.time_seconds > 0.0).then(|| profit / (plan.time_seconds / 3600.0));
    Job {
        lines,
        product_quote,
        time_seconds: plan.time_seconds,
        eiv,
        eiv_gap,
        install,
        material_cost,
        output: plan.output,
        revenue,
        cost,
        profit,
        complete,
        per_hour,
    }
}
