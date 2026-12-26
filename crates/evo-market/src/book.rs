//! Best prices out of an order book and the header-strip quote (eve `market.ts`), and a book as price levels (eve `fit/pricing.ts`).

use crate::depth::DepthLevel;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    pub is_buy_order: bool,
    pub price: f64,
    pub location_id: Option<i64>,
}

/// an empty side is 0, which cannot be told from a real price: prefer [`BestOrNull`] in new code
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Best {
    pub sell: f64,
    pub buy: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BestOrNull {
    pub sell: Option<f64>,
    pub buy: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quote {
    pub mid: f64,
    /// percent against the last completed day
    pub ch: f64,
}

/// `station` confines the book to one location: hub prices mean the hub station, not the whole region
fn in_scope(o: &Order, station: Option<i64>) -> bool {
    station.is_none() || o.location_id == station
}

/// sell is the lowest ask, buy the highest bid; 0 for an empty side
pub fn book_best(orders: &[Order], station: Option<i64>) -> Best {
    let (mut sell, mut buy) = (f64::INFINITY, 0.0);
    for o in orders.iter().filter(|o| in_scope(o, station)) {
        if o.is_buy_order {
            if o.price > buy {
                buy = o.price;
            }
        } else if o.price < sell {
            sell = o.price;
        }
    }
    Best { sell: if sell.is_finite() { sell } else { 0.0 }, buy }
}

/// the same reduction, with `None` for an empty side
pub fn book_best_or_null(orders: &[Order], station: Option<i64>) -> BestOrNull {
    let (mut sell, mut buy): (Option<f64>, Option<f64>) = (None, None);
    for o in orders.iter().filter(|o| in_scope(o, station)) {
        if o.is_buy_order {
            if buy.is_none_or(|b| o.price > b) {
                buy = Some(o.price);
            }
        } else if sell.is_none_or(|s| o.price < s) {
            sell = Some(o.price);
        }
    }
    BestOrNull { sell, buy }
}

/// The midpoint of the best bid and ask at the hub station, falling back to the last daily average and then a reference price when a
/// side is empty. ESI history ends at the last completed day, so the change is measured against that: a live mid against yesterday's
/// average, or, when the mid is itself yesterday's average, against the day before. `hist` is the daily averages, oldest first.
pub fn tick_quote(orders: &[Order], hist: &[f64], reference: Option<f64>, station: Option<i64>) -> Quote {
    let BestOrNull { sell, buy } = book_best_or_null(orders, station);
    let last = hist.last().copied();
    let before = if hist.len() >= 2 { Some(hist[hist.len() - 2]) } else { None };
    let (mid, prev) = match (sell, buy) {
        (Some(s), Some(b)) => {
            let mid = (s + b) / 2.0;
            (mid, last.unwrap_or(mid))
        }
        _ => {
            let mid = last.or(reference).unwrap_or(0.0);
            (mid, before.or(last).unwrap_or(mid))
        }
    };
    // `prev ? ... : 0`: zero, and NaN, are falsy
    let ch = if prev != 0.0 && !prev.is_nan() { ((mid - prev) / prev) * 100.0 } else { 0.0 };
    Quote { mid, ch }
}

/// a resting order as [`to_book`] reads it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resting {
    pub is_buy_order: bool,
    pub price: f64,
    pub volume_remain: f64,
    pub location_id: i64,
}

/// a book pooled by price: asks cheapest first, bids dearest first, and how many orders went into each side
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub sells: Vec<DepthLevel>,
    pub buys: Vec<DepthLevel>,
    pub sell_orders: usize,
    pub buy_orders: usize,
}

/// orders pooled into price levels (eve `toBook`). An order with no units or no price is not in the book, and neither is one outside
/// `station` when a station is given. Orders at one price add up in the order they came, like the original's map does.
pub fn to_book(orders: &[Resting], station: Option<i64>) -> Book {
    let (mut sells, mut buys): (Vec<DepthLevel>, Vec<DepthLevel>) = (Vec::new(), Vec::new());
    for o in orders {
        if station.is_some_and(|s| o.location_id != s) {
            continue;
        }
        // `!(x > 0)` in the original: a NaN is out too
        if !positive(o.volume_remain) || !positive(o.price) {
            continue;
        }
        (if o.is_buy_order { &mut buys } else { &mut sells }).push(DepthLevel { p: o.price, v: o.volume_remain });
    }
    let (sell_orders, buy_orders) = (sells.len(), buys.len());
    Book { sells: pool(sells, 1.0), buys: pool(buys, -1.0), sell_orders, buy_orders }
}

fn positive(x: f64) -> bool {
    x > 0.0
}

/// one level per price, in price order (`dir` 1 up, -1 down); a stable sort keeps the encounter order of orders at one price, so the
/// volumes are added in the order the original adds them
fn pool(mut side: Vec<DepthLevel>, dir: f64) -> Vec<DepthLevel> {
    side.sort_by(|a, b| (dir * a.p).total_cmp(&(dir * b.p)));
    let mut out: Vec<DepthLevel> = Vec::with_capacity(side.len());
    for l in side {
        match out.last_mut() {
            Some(last) if last.p == l.p => last.v += l.v,
            _ => out.push(l),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// volumes at one price are added in the order the orders came, which with fractions is not the same sum in another order
    #[test]
    fn a_long_book_is_pooled_in_the_order_it_came() {
        let orders: Vec<Resting> = (0..300)
            .map(|i| Resting {
                is_buy_order: false,
                price: [5.0, 6.0, 7.0][i % 3],
                // fractions of very different size: the rounding of the sum depends on the order they are added in
                volume_remain: if i % 7 == 0 { 1e9 + i as f64 } else { 0.1 + (i as f64) * 1e-7 },
                location_id: 1,
            })
            .collect();
        let got = to_book(&orders, None);
        for l in &got.sells {
            let mut want = None;
            for o in orders.iter().filter(|o| o.price == l.p) {
                want = Some(want.map_or(o.volume_remain, |w| w + o.volume_remain));
            }
            assert_eq!(l.v, want.unwrap(), "the level at {}", l.p);
        }
        assert_eq!(got.sells.iter().map(|l| l.p).collect::<Vec<_>>(), vec![5.0, 6.0, 7.0]);
        assert_eq!(got.sell_orders, 300);
    }
}
