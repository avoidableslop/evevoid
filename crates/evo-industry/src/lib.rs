//! The industry arithmetic of eve.xcy.cx (`src/lib/eve/industry/formulas.ts`, `rigs.ts` and `depth-price.ts`), ported function for
//! function, and the way `features/industry/index.tsx` puts them together to price one build job.
//!
//! Pure: numbers in, numbers out. Every function keeps the order of operations of the TypeScript so that the answers agree to the last
//! bit; `tests/parity.rs` replays what eve's own code answered (`tools/gen-industry.mjs` runs it and writes the fixture).
//!
//! What is here is one job at a time, the flat bill of materials: the page's calculator with "expand" off. The recursive make-or-buy
//! tree, invention, research and the multi-target plan are separate pieces of eve and are not ported yet.

pub mod formulas;
pub mod job;
pub mod quote;

pub use formulas::{
    ALPHA_CLONE_TAX, DEFAULT_FACILITY_TAX, JobCost, JobOpts, STRUCTURES, Sec, Structure, StructureKind, adjusted_material_quantity, job_cost,
    job_material_quantity, job_time_seconds, scc_surcharge, sec_mult,
};
pub use job::{Job, JobLine, JobSpec, Need, Plan, facility_mult, plan, settle};
pub use quote::{BookLevels, PriceRole, PriceSide, Pricing, UnitQuote, Walk, quote_from, quote_unit, walk};
