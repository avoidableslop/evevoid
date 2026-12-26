//! `formulas.ts`: material quantities, job time, the install cost of a job, and the structures of `shared.ts` that bonus them.

use evo_market::js;
use evo_sde::industry::Activity;

/// where the structure stands: rigs bonus more the further from high security
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sec {
    High,
    Low,
    Null,
}

impl Sec {
    pub const ALL: [Sec; 3] = [Sec::High, Sec::Low, Sec::Null];

    /// the page's `hs`, `ls`, `ns`
    pub fn id(self) -> &'static str {
        match self {
            Sec::High => "hs",
            Sec::Low => "ls",
            Sec::Null => "ns",
        }
    }

    pub fn from_id(s: &str) -> Option<Sec> {
        Sec::ALL.into_iter().find(|x| x.id() == s)
    }
}

/// `RIG_SEC_MULT`: manufacturing rigs scale 1.0 / 1.9 / 2.1, reaction rigs 1.0 / 1.0 / 1.1
pub fn sec_mult(activity: Activity, sec: Sec) -> f64 {
    match (activity, sec) {
        (Activity::Manufacturing, Sec::High) | (Activity::Reaction, Sec::High) | (Activity::Reaction, Sec::Low) => 1.0,
        (Activity::Manufacturing, Sec::Low) => 1.9,
        (Activity::Manufacturing, Sec::Null) => 2.1,
        (Activity::Reaction, Sec::Null) => 1.1,
    }
}

/// per-unit quantity after ME and the structure's material bonus, never below one
pub fn adjusted_material_quantity(base: f64, me: f64, structure_material_bonus: f64) -> f64 {
    let q = base * (1.0 - me / 100.0) * (1.0 - structure_material_bonus);
    // `Math.max(1, x)`: a NaN stays NaN
    if q.is_nan() { q } else { q.max(1.0) }
}

fn r2(n: f64) -> f64 {
    js::round(n * 100.0) / 100.0
}

/// what a job needs of one material: each job of `runs_per_job` runs rounds its own requirement up, so the single-job case reduces to the
/// classic formula. Rounded to cents before the ceiling, because 0.9 x 10 is 9.000000000000002 in floating point and would cost a unit.
pub fn job_material_quantity(adjusted_per_unit: f64, total_runs: f64, runs_per_job: f64) -> f64 {
    if total_runs <= 0.0 {
        return 0.0;
    }
    let batch = 1.0f64.max(runs_per_job.min(total_runs));
    let full = (total_runs / batch).floor();
    let rem = total_runs % batch;
    let per_full = batch.max(r2(adjusted_per_unit * batch).ceil());
    let rem_qty = if rem > 0.0 { rem.max(r2(adjusted_per_unit * rem).ceil()) } else { 0.0 };
    full * per_full + rem_qty
}

/// seconds a job takes; a reaction never benefits from TE
pub fn job_time_seconds(base_per_run: f64, runs: f64, te: f64, facility_time_bonus: f64, activity: Activity) -> f64 {
    let e = if activity == Activity::Reaction { 0.0 } else { te };
    base_per_run * runs * (1.0 - e / 100.0) * (1.0 - facility_time_bonus)
}

pub const SCC_SURCHARGE_STANDARD: f64 = 0.04;
pub const SCC_SURCHARGE_RESEARCH: f64 = 0.02;
pub const DEFAULT_FACILITY_TAX: f64 = 0.0025;
pub const ALPHA_CLONE_TAX: f64 = 0.0025;

/// the surcharge by activity name (the research spellings are the page's too)
pub fn scc_surcharge(activity: &str) -> f64 {
    match activity {
        "research_me" | "research_te" | "research_material" | "research_time" => SCC_SURCHARGE_RESEARCH,
        _ => SCC_SURCHARGE_STANDARD,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JobOpts {
    pub structure_role_bonus_pct: Option<f64>,
    pub facility_tax_pct: Option<f64>,
    pub is_alpha: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JobCost {
    pub eiv: f64,
    pub system_cost_index: f64,
    pub structure_role_bonus_pct: f64,
    pub sci_amount: f64,
    pub role_bonus_reduction: f64,
    pub gross_cost: f64,
    pub scc_amount: f64,
    pub facility_tax_amount: f64,
    pub alpha_tax_amount: f64,
    pub total_job_cost: f64,
}

/// the install cost of a job. After the Viridian update (2023) the surcharge, the facility tax and the alpha tax all fall on the estimated
/// item value itself; only the system-cost-index part gets the structure's role-bonus reduction.
pub fn job_cost(eiv: f64, system_cost_index: f64, activity: &str, o: JobOpts) -> JobCost {
    let role_pct = o.structure_role_bonus_pct.unwrap_or(0.0);
    let tax_pct = o.facility_tax_pct.unwrap_or(DEFAULT_FACILITY_TAX * 100.0);
    let sci = eiv * system_cost_index;
    let role_red = sci * (role_pct / 100.0);
    let gross = sci - role_red;
    let scc = eiv * scc_surcharge(activity);
    let tax = eiv * (tax_pct / 100.0);
    let alpha = if o.is_alpha { eiv * ALPHA_CLONE_TAX } else { 0.0 };
    JobCost {
        eiv,
        system_cost_index,
        structure_role_bonus_pct: role_pct,
        sci_amount: sci,
        role_bonus_reduction: role_red,
        gross_cost: gross,
        scc_amount: scc,
        facility_tax_amount: tax,
        alpha_tax_amount: alpha,
        total_job_cost: gross + scc + tax + alpha,
    }
}

/// what a structure may do: an NPC station anything, an engineering complex builds, a refinery reacts
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureKind {
    Any,
    Only(Activity),
}

/// a facility preset (`shared.ts`): percent off materials and time for what it is built for, its tax in percent, the size of rig set it
/// takes, and the percent its role takes off the system cost index
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Structure {
    pub id: &'static str,
    pub name: &'static str,
    pub material: f64,
    pub time: f64,
    pub tax: f64,
    pub set: &'static str,
    pub kind: StructureKind,
    pub cost: f64,
}

impl Structure {
    pub fn serves(&self, activity: Activity) -> bool {
        match self.kind {
            StructureKind::Any => true,
            StructureKind::Only(a) => a == activity,
        }
    }
}

use Activity::{Manufacturing as M, Reaction as R};

pub const STRUCTURES: [Structure; 6] = [
    Structure { id: "npc", name: "NPC station", material: 0.0, time: 0.0, tax: 0.25, set: "-", kind: StructureKind::Any, cost: 0.0 },
    Structure { id: "raitaru", name: "Raitaru", material: 1.0, time: 15.0, tax: 4.0, set: "M", kind: StructureKind::Only(M), cost: 3.0 },
    Structure { id: "azbel", name: "Azbel", material: 1.0, time: 20.0, tax: 4.0, set: "L", kind: StructureKind::Only(M), cost: 4.0 },
    Structure { id: "sotiyo", name: "Sotiyo", material: 1.0, time: 30.0, tax: 4.0, set: "XL", kind: StructureKind::Only(M), cost: 5.0 },
    Structure { id: "athanor", name: "Athanor", material: 0.0, time: 0.0, tax: 4.0, set: "M", kind: StructureKind::Only(R), cost: 0.0 },
    Structure { id: "tatara", name: "Tatara", material: 0.0, time: 25.0, tax: 4.0, set: "L", kind: StructureKind::Only(R), cost: 0.0 },
];
