//! `depth-price.ts` and the `walk` of `fit/pricing.ts`: what a unit costs or earns once the quantity is counted.
//!
//! Two legs are instant and so depth-bound: paying on the sell side hits the asks, getting on the buy side dumps into the bids. The other two
//! are resting orders and read the touch. Units a book cannot supply are priced at the worst level reached (a floor, and `short` says so);
//! units a book cannot absorb earn nothing.
//!
//! Book levels come from eve's `toBook`, which drops zero prices and zero volumes, so no level here is NaN; `f64::min` therefore stands for
//! `Math.min` without the NaN corner.

use std::collections::HashMap;

use evo_market::DepthLevel;

/// which side of the hub book the job is priced off: `Sell` is the asks (instant buys in, listed orders out), `Buy` the bids (placed
/// bids in, instant dump out)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceSide {
    Sell,
    Buy,
}

impl PriceSide {
    pub fn id(self) -> &'static str {
        match self {
            PriceSide::Sell => "sell",
            PriceSide::Buy => "buy",
        }
    }

    pub fn from_id(s: &str) -> Option<PriceSide> {
        match s {
            "sell" => Some(PriceSide::Sell),
            "buy" => Some(PriceSide::Buy),
            _ => None,
        }
    }
}

/// `Pay` is a material being bought; `Get` a product being sold
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceRole {
    Pay,
    Get,
}

impl PriceRole {
    pub fn id(self) -> &'static str {
        match self {
            PriceRole::Pay => "pay",
            PriceRole::Get => "get",
        }
    }

    pub fn from_id(s: &str) -> Option<PriceRole> {
        match s {
            "pay" => Some(PriceRole::Pay),
            "get" => Some(PriceRole::Get),
            _ => None,
        }
    }
}

/// one hub's book as aggregated levels: asks cheapest first, bids dearest first
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BookLevels {
    pub asks: Vec<DepthLevel>,
    pub bids: Vec<DepthLevel>,
}

/// what eating `qty` units off one side of a book comes to
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walk {
    pub filled: f64,
    pub total: f64,
    pub avg: f64,
    pub worst: f64,
    pub best: f64,
    pub slip: f64,
    pub short: f64,
}

/// `walk(side, qty)`: take from the best level outward until `qty` is met or the book runs out
pub fn walk(side: &[DepthLevel], qty: f64) -> Walk {
    let mut left = qty;
    let mut total = 0.0;
    let mut worst = 0.0;
    let best = side.first().map_or(0.0, |l| l.p);
    for l in side {
        if left <= 0.0 {
            break;
        }
        let take = left.min(l.v);
        total += take * l.p;
        left -= take;
        worst = l.p;
    }
    let filled = qty - left;
    let avg = if filled > 0.0 { total / filled } else { 0.0 };
    let slip = if best > 0.0 && filled > 0.0 { (avg - best).abs() / best } else { 0.0 };
    Walk { filled, total, avg, worst, best, slip, short: left }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitQuote {
    /// average isk per unit for the quantity asked
    pub unit: f64,
    /// the best price on the side the quote reads
    pub touch: f64,
    /// how far the average sits from the touch, as a fraction: above zero is worse for the trader
    pub slip: f64,
    /// units the book cannot supply (pay) or absorb (get) at any price
    pub short: f64,
    /// whether the book was walked; false means the touch rate, depth not in play
    pub walked: bool,
}

/// is this leg an instant trade against the book, so that depth matters?
pub fn is_instant(role: PriceRole, side: PriceSide) -> bool {
    (role == PriceRole::Pay) == (side == PriceSide::Sell)
}

/// the price of one unit when `qty` of them move. `touch` is the one-price answer and the fallback when no levels are in hand; `None` only
/// when nothing prices it
pub fn quote_unit(role: PriceRole, side: PriceSide, qty: f64, touch: Option<f64>, book: Option<&BookLevels>) -> Option<UnitQuote> {
    let levels = book.map(|b| if role == PriceRole::Pay { &b.asks } else { &b.bids });
    let usable = levels.filter(|l| !l.is_empty());
    // `!(qty > 0)`: a NaN quantity reads the touch too
    let Some(levels) = usable.filter(|_| is_instant(role, side) && qty > 0.0) else {
        return touch.filter(|t| *t > 0.0).map(|t| UnitQuote { unit: t, touch: t, slip: 0.0, short: 0.0, walked: false });
    };
    let w = walk(levels, qty);
    let best = levels[0].p;
    let total = if role == PriceRole::Pay { w.total + w.short * w.worst } else { w.total };
    let unit = total / qty;
    let slip = if role == PriceRole::Pay { (unit - best) / best } else { (best - unit) / best };
    Some(UnitQuote { unit, touch: best, slip, short: w.short, walked: true })
}

/// the price maps the job reads: the touch on each side by type, and the book levels where they were fetched
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pricing {
    pub sell: HashMap<u32, f64>,
    pub buy: HashMap<u32, f64>,
    pub books: HashMap<u32, BookLevels>,
}

/// `quoteFrom`: the full quote for one type, quantity and leg
pub fn quote_from(src: &Pricing, side: PriceSide, role: PriceRole, type_id: u32, qty: f64) -> Option<UnitQuote> {
    let touch = match side {
        PriceSide::Sell => src.sell.get(&type_id),
        PriceSide::Buy => src.buy.get(&type_id),
    };
    quote_unit(role, side, qty, touch.copied(), src.books.get(&type_id))
}
