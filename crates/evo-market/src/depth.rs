//! What a trade is worth once the second price level is counted (eve `depth.ts`).
//!
//! Pricing a lane at the touch (best ask to best bid, times the volume at the touch) makes a thin book and a deep one look alike.
//! [`walk_arb`] eats both books together: buy from the asks upward, sell into the bids downward, for as long as the next unit still
//! pays after tax and, where the leg is a placed order, broker fee. Callers keep the levels and walk again when the fees change.

use crate::fees::Fees;

/// float noise from the factor arithmetic must not turn a break-even pair into a 1e-14 isk profit
const EPS: f64 = 1e-9;

/// units resting at an exact price
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthLevel {
    pub p: f64,
    pub v: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArbOpts {
    /// the buy leg is a placed bid (broker fee on the cost); false: hauling and day trading hit the ask
    pub buy_placed: bool,
    /// the sell leg is a listed ask (broker fee on the proceeds); false: the walk sells into resting bids, which pays tax only
    pub sell_placed: bool,
    /// the least acceptable net margin per unit, as a fraction of the unit's cost; 0 is break-even
    pub min_margin: f64,
    /// isk per unit moved that is neither cost nor proceeds, freight: a unit has to cover its own carry
    pub carry: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArbStep {
    /// units moved on this pair of levels
    pub qty: f64,
    /// price paid and price received on this pair
    pub buy: f64,
    pub sell: f64,
    /// net isk per unit on this pair, after tax, any broker fee and carry
    pub unit: f64,
    /// running totals through this step: the marginal-profit curve
    pub cum_qty: f64,
    pub cum_net: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArbLimit {
    /// the next pair no longer clears the margin floor
    Margin,
    /// every ask was consumed while the bids still paid
    Asks,
    /// every bid was consumed while the asks were still cheap enough
    Bids,
    /// a side was empty
    None,
}

/// the first pair of levels that did not clear
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub buy: f64,
    pub sell: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArbWalk {
    /// units the books can carry at a profit
    pub qty: f64,
    /// isk laid out, broker fee included when the buy leg is placed
    pub capital: f64,
    /// isk banked after sales tax (and broker fee when the sale is listed)
    pub proceeds: f64,
    /// isk spent on carry
    pub freight: f64,
    /// proceeds - capital - freight
    pub net: f64,
    /// net as a fraction of capital; 0 when nothing moves
    pub net_pct: f64,
    /// quantity-weighted gross prices over the walk; 0 when nothing moves
    pub avg_buy: f64,
    pub avg_sell: f64,
    pub steps: Vec<ArbStep>,
    /// where the walk stops; `None` when a book ran out first
    pub stop: Option<Stop>,
    pub limit: ArbLimit,
}

/// levels with units and a finite price and volume, sorted (`dir` 1: cheapest first; -1: dearest first). A stable sort, like the original's.
fn clean(side: &[DepthLevel], dir: f64) -> Vec<DepthLevel> {
    let mut v: Vec<DepthLevel> = side.iter().copied().filter(|l| l.v > 0.0 && l.p > 0.0 && l.p.is_finite() && l.v.is_finite()).collect();
    v.sort_by(|a, b| (dir * (a.p - b.p)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
    v
}

/// Walk two books together. `asks` and `bids` are aggregated price levels in any order. The marginal net per unit only falls as the
/// walk deepens, so the stop point is also the quantity that maximises total net.
pub fn walk_arb(asks: &[DepthLevel], bids: &[DepthLevel], fees: &Fees, opts: &ArbOpts) -> ArbWalk {
    let ArbOpts { buy_placed, sell_placed, min_margin, carry } = *opts;
    let (a, b) = (clean(asks, 1.0), clean(bids, -1.0));
    let sf = 1.0 - fees.sales - if sell_placed { fees.broker } else { 0.0 };
    let bf = 1.0 + if buy_placed { fees.broker } else { 0.0 };

    let mut steps: Vec<ArbStep> = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    let (mut ai, mut bj) = (a.first().map_or(0.0, |l| l.v), b.first().map_or(0.0, |l| l.v));
    let (mut qty, mut capital, mut proceeds, mut freight, mut gross_buy, mut gross_sell) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut stop = None;
    let mut limit = ArbLimit::None;

    while i < a.len() && j < b.len() {
        let (buy, sell) = (a[i].p, b[j].p);
        let cost = buy * bf;
        let unit = sell * sf - cost - carry;
        // `!(unit > EPS) || unit < minMargin * cost`
        if unit.is_nan() || unit <= EPS || unit < min_margin * cost {
            stop = Some(Stop { buy, sell });
            limit = ArbLimit::Margin;
            break;
        }
        let q = f64::min(ai, bj);
        qty += q;
        capital += q * cost;
        proceeds += q * sell * sf;
        freight += q * carry;
        gross_buy += q * buy;
        gross_sell += q * sell;
        steps.push(ArbStep { qty: q, buy, sell, unit, cum_qty: qty, cum_net: proceeds - capital - freight });
        ai -= q;
        bj -= q;
        if ai <= 0.0 {
            i += 1;
            ai = a.get(i).map_or(0.0, |l| l.v);
        }
        if bj <= 0.0 {
            j += 1;
            bj = b.get(j).map_or(0.0, |l| l.v);
        }
    }
    // no pair failed: one side ran dry (asks win a tie, the sourcing side)
    if stop.is_none() && !a.is_empty() && !b.is_empty() {
        limit = if i >= a.len() { ArbLimit::Asks } else { ArbLimit::Bids };
    }

    let net = proceeds - capital - freight;
    ArbWalk {
        qty,
        capital,
        proceeds,
        freight,
        net,
        net_pct: if capital > 0.0 { net / capital } else { 0.0 },
        avg_buy: if qty > 0.0 { gross_buy / qty } else { 0.0 },
        avg_sell: if qty > 0.0 { gross_sell / qty } else { 0.0 },
        steps,
        stop,
        limit,
    }
}

/// Drop the levels a walk against the other side could never reach: an ask at or above the best bid, or a bid at or below the best ask,
/// cannot profit under any fee profile. Lets a scanner keep a small, lossless copy of each book and walk it again when fees change.
/// The first level dropped on each side is kept, because it is where the full walk stops; without it the trimmed walk would end on
/// "asks" or "bids" and name the wrong limit. It can never be filled at a profit, so it adds no units.
pub fn trim_for_arb(asks: &[DepthLevel], bids: &[DepthLevel]) -> (Vec<DepthLevel>, Vec<DepthLevel>) {
    // a side with nothing on it has nothing to walk
    if asks.is_empty() || bids.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let min_ask = asks.iter().fold(f64::INFINITY, |m, l| if l.p < m { l.p } else { m });
    let max_bid = bids.iter().fold(0.0, |m, l| if l.p > m { l.p } else { m });
    let mut keep_asks: Vec<DepthLevel> = asks.iter().copied().filter(|l| l.p < max_bid).collect();
    let mut keep_bids: Vec<DepthLevel> = bids.iter().copied().filter(|l| l.p > min_ask).collect();
    let by = |dir: f64| move |x: &DepthLevel, y: &DepthLevel| (dir * (x.p - y.p)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal);
    let mut dropped_asks: Vec<DepthLevel> = asks.iter().copied().filter(|l| l.p >= max_bid).collect();
    let mut dropped_bids: Vec<DepthLevel> = bids.iter().copied().filter(|l| l.p <= min_ask).collect();
    dropped_asks.sort_by(by(1.0));
    dropped_bids.sort_by(by(-1.0));
    keep_asks.extend(dropped_asks.first().copied());
    keep_bids.extend(dropped_bids.first().copied());
    (keep_asks, keep_bids)
}
