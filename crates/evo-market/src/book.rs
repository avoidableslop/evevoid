//! Best prices out of an order book and the header-strip quote (eve `market.ts`).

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
