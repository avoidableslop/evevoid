//! The market arithmetic of eve.xcy.cx (`src/lib/eve/market.ts` and `depth.ts`), ported function for function.
//!
//! Pure: numbers in, numbers out. Every function keeps the order of operations of the TypeScript, so that the answers are the
//! same to the last bit; `tests/parity.rs` replays what eve's own code answered (`tools/gen-market.mjs` runs it and writes the
//! fixture) for thousands of inputs, edge cases included.
//!
//! `NaN` and the infinities are treated as JavaScript treats them, because eve's callers can hand them over.

pub mod book;
pub mod depth;
pub mod fees;
pub mod js;

pub use book::{Best, BestOrNull, Book, Order, Quote, Resting, book_best, book_best_or_null, tick_quote, to_book};
pub use depth::{ArbLimit, ArbOpts, ArbStep, ArbWalk, DepthLevel, Stop, trim_for_arb, walk_arb};
pub use fees::{
    BROKER_FEE_BASE, DEFAULT_FEE_PROFILE, FeeProfile, Fees, MIN_BROKER_ISK, NetOpts, SALES_TAX_BASE, STRUCTURE_SCC_BROKER, broker_fee_isk, broker_fee_rate,
    fees_for, injector_sp, net_of, outbid_price, price_tick, purchase_cost, relist_fee, sale_proceeds, sales_tax_rate, undercut_price,
};
