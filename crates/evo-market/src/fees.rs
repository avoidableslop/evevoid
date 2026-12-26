//! Trading friction and the price grid (eve `market.ts`). Fee model per CCP's "Broker Fee and Sales Tax" article and the EVE-Uni
//! "Trading" page: sales tax on every sale, broker fee on every order that is *placed*, a discounted fee to relist.

use crate::js;

/// base sales tax since patch 22.02 (2025-03-12)
pub const SALES_TAX_BASE: f64 = 0.075;
pub const BROKER_FEE_BASE: f64 = 0.03;
/// an Upwell structure's fixed surcharge on top of its owner's percentage
pub const STRUCTURE_SCC_BROKER: f64 = 0.005;
/// the least isk any broker or relist fee costs
pub const MIN_BROKER_ISK: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeeProfile {
    /// Accounting 0..5: sales tax falls by 11% of the base per level
    pub accounting: f64,
    /// Broker Relations 0..5: the NPC broker fee falls 0.3 points per level
    pub broker_relations: f64,
    /// Advanced Broker Relations 0..5: the relist discount only, never the first broker fee
    pub advanced_broker: f64,
    /// unmodified standing toward the station's faction, 0..10
    pub faction_standing: f64,
    /// unmodified standing toward the station's owning corporation, 0..10
    pub corp_standing: f64,
    /// trading in a player structure: the owner's broker percentage (0.01 is 1%); `None` is an NPC station
    pub structure_owner_pct: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fees {
    pub sales: f64,
    pub broker: f64,
}

/// a maxed trader at neutral standings: what every calculator starts from
pub const DEFAULT_FEE_PROFILE: FeeProfile =
    FeeProfile { accounting: 5.0, broker_relations: 5.0, advanced_broker: 0.0, faction_standing: 0.0, corp_standing: 0.0, structure_owner_pct: None };

/// a skill or standing clamped to 0..=max; anything that is not a number is 0
fn lvl(v: f64, max: f64) -> f64 {
    max.min(0.0f64.max(if v.is_finite() { v } else { 0.0 }))
}

pub fn sales_tax_rate(accounting: f64) -> f64 {
    SALES_TAX_BASE * (1.0 - 0.11 * lvl(accounting, 5.0))
}

pub fn broker_fee_rate(p: &FeeProfile) -> f64 {
    if let Some(pct) = p.structure_owner_pct {
        return STRUCTURE_SCC_BROKER + 0.0f64.max(pct);
    }
    0.01f64.max(BROKER_FEE_BASE - 0.003 * lvl(p.broker_relations, 5.0) - 0.0003 * lvl(p.faction_standing, 10.0) - 0.0002 * lvl(p.corp_standing, 10.0))
}

pub fn fees_for(p: &FeeProfile) -> Fees {
    Fees { sales: sales_tax_rate(p.accounting), broker: broker_fee_rate(p) }
}

impl Default for Fees {
    /// the fees of [`DEFAULT_FEE_PROFILE`]
    fn default() -> Fees {
        fees_for(&DEFAULT_FEE_PROFILE)
    }
}

/// isk charged to place an order worth `value` at broker rate `broker_pct`
pub fn broker_fee_isk(value: f64, broker_pct: f64) -> f64 {
    MIN_BROKER_ISK.max(value * broker_pct)
}

/// isk charged to modify an order from `old_value` to `new_value`:
/// `(1 - (50% + 6% x AdvancedBrokerRelations)) x fee x new + fee x max(new - old, 0)`
pub fn relist_fee(new_value: f64, old_value: f64, broker_pct: f64, advanced_broker: f64) -> f64 {
    let keep = 1.0 - (0.5 + 0.06 * lvl(advanced_broker, 5.0));
    let raw = keep * broker_pct * new_value + broker_pct * 0.0f64.max(new_value - old_value);
    MIN_BROKER_ISK.max(raw)
}

/// how a trade is made: the broker fee is charged only on orders you *place*; hitting the book pays none, sales tax is always due
#[derive(Clone, Copy, Debug)]
pub struct NetOpts {
    pub buy_placed: bool,
    pub sell_placed: bool,
    pub fees: Fees,
}

impl Default for NetOpts {
    /// both legs placed, the station-trading round trip, at the default fees
    fn default() -> NetOpts {
        NetOpts { buy_placed: true, sell_placed: true, fees: Fees::default() }
    }
}

/// buy at `buy`, sell at `sell`: net isk, and net as a fraction of the isk committed
pub fn net_of(sell: f64, buy: f64, o: &NetOpts) -> (f64, f64) {
    let cost = buy * (1.0 + if o.buy_placed { o.fees.broker } else { 0.0 });
    let net = sell * (1.0 - o.fees.sales - if o.sell_placed { o.fees.broker } else { 0.0 }) - cost;
    (net, if cost > 0.0 { net / cost } else { 0.0 })
}

/// isk banked from selling `gross` worth: sales tax always, the broker fee only when the sale is a listed order
pub fn sale_proceeds(gross: f64, fees: &Fees, listed: bool) -> f64 {
    gross * (1.0 - fees.sales - if listed { fees.broker } else { 0.0 })
}

/// isk paid to acquire `gross` worth: the broker fee only when the buy is a placed bid
pub fn purchase_cost(gross: f64, fees: &Fees, placed: bool) -> f64 {
    gross * (1.0 + if placed { fees.broker } else { 0.0 })
}

/// sp a scaling injector of `nominal` sp grants at `total_sp`: full under 5m, 80% to 50m, 60% to 80m, 30% above
pub fn injector_sp(nominal: f64, total_sp: f64) -> f64 {
    let f = if total_sp < 5_000_000.0 {
        1.0
    } else if total_sp < 50_000_000.0 {
        0.8
    } else if total_sp < 80_000_000.0 {
        0.6
    } else {
        0.3
    };
    js::round(nominal * f)
}

/// Order prices carry at most 4 significant figures with a 0.01 isk floor, so a one-tick undercut is measured on the grid of the price
/// you land on: stepping below 1,000 lands on 999.9, not 999.
pub fn price_tick(p: f64) -> f64 {
    0.01f64.max(10f64.powf((1.0f64.max(p)).log10().floor() - 3.0))
}

fn snap(v: f64, tick: f64) -> f64 {
    js::round(v / tick) * tick
}

/// lowest price that still beats a buy order resting at `p`
pub fn outbid_price(p: f64) -> f64 {
    let t = price_tick(p);
    js::fixed2(snap(p + t, t))
}

/// highest price that still undercuts a sell order resting at `p`
pub fn undercut_price(p: f64) -> f64 {
    // the tick of the decade just below p when p sits on a decade boundary
    let t = price_tick(p * (1.0 - 1e-12));
    0.01f64.max(js::fixed2(snap(p - t, t)))
}
