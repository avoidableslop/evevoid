//! What the market desk shows, worked out from a book and a history and nothing else: no window, no network, no clock. Everything here is
//! eve's own arithmetic (`evo-market`) put in the shape the page draws, so a number on the page can be checked by hand against the orders.

use evo_esi::{HistoryDay, MarketOrder};
use evo_market::{
    ArbOpts, ArbWalk, BestOrNull, DepthLevel, Fees, NetOpts, Order, Resting, book_best_or_null, net_of, outbid_price, tick_quote, to_book, undercut_price,
    walk_arb,
};

/// levels the book tables show on each side
pub const ROWS: usize = 10;

fn loc(id: u64) -> i64 {
    i64::try_from(id).unwrap_or(i64::MAX)
}

fn resting(o: &MarketOrder) -> Resting {
    Resting { is_buy_order: o.is_buy_order, price: o.price, volume_remain: o.volume_remain as f64, location_id: loc(o.location_id) }
}

/// one price on one side, with what it takes to buy (or sell) down to it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub price: f64,
    pub units: f64,
    pub cum_units: f64,
    pub cum_isk: f64,
}

/// one side of a book, best price first
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    pub levels: Vec<Level>,
    /// orders behind the levels
    pub orders: usize,
}

impl Side {
    fn of(levels: &[DepthLevel], orders: usize) -> Side {
        let (mut units, mut isk) = (0.0, 0.0);
        let levels = levels
            .iter()
            .map(|l| {
                units += l.v;
                isk += l.v * l.p;
                Level { price: l.p, units: l.v, cum_units: units, cum_isk: isk }
            })
            .collect();
        Side { levels, orders }
    }

    pub fn units(&self) -> f64 {
        self.levels.last().map_or(0.0, |l| l.cum_units)
    }

    pub fn isk(&self) -> f64 {
        self.levels.last().map_or(0.0, |l| l.cum_isk)
    }

    /// units resting at `price` or better: an ask side counts what is at or under it, a bid side what is at or over it
    pub fn units_to(&self, price: f64, asks: bool) -> f64 {
        let n = self.levels.partition_point(|l| if asks { l.price <= price } else { l.price >= price });
        if n == 0 { 0.0 } else { self.levels[n - 1].cum_units }
    }
}

/// the same-station flip: one tick over the best bid, one tick under the best ask
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trade {
    pub bid: f64,
    pub ask: f64,
    /// isk per unit after sales tax and the broker fee on both orders
    pub net: f64,
    /// net as a fraction of the isk laid out
    pub roi: f64,
}

/// what one hub's book comes to
#[derive(Clone, Debug, PartialEq)]
pub struct Snap {
    pub best: BestOrNull,
    /// the middle of the best bid and ask; `None` when a side is empty
    pub mid: Option<f64>,
    /// `(ask - bid) / ask`, as eve states it
    pub spread: Option<f64>,
    /// percent against the last completed day, when the history is in
    pub change: Option<f64>,
    pub asks: Side,
    pub bids: Side,
    pub trade: Option<Trade>,
}

/// `orders` is the whole book of the region; `station` confines it to the hub (a book with no station is the whole region's).
/// `average` is the daily averages, oldest first, or none when the history is not in yet.
pub fn snap(orders: &[MarketOrder], station: Option<u64>, average: &[f64], fees: Fees) -> Snap {
    let station = station.map(loc);
    let plain: Vec<Order> = orders.iter().map(|o| Order { is_buy_order: o.is_buy_order, price: o.price, location_id: Some(loc(o.location_id)) }).collect();
    let best = book_best_or_null(&plain, station);
    let rows: Vec<Resting> = orders.iter().map(resting).collect();
    let book = to_book(&rows, station);
    let mid = best.sell.zip(best.buy).map(|(s, b)| (s + b) / 2.0);
    let spread = best.sell.zip(best.buy).filter(|(s, b)| *s > 0.0 && *b > 0.0).map(|(s, b)| (s - b) / s);
    let change = (!average.is_empty() && (mid.is_some() || best.sell.is_some() || best.buy.is_some())).then(|| tick_quote(&plain, average, None, station).ch);
    let trade = best.sell.zip(best.buy).map(|(ask, bid)| {
        let (bid, ask) = (outbid_price(bid), undercut_price(ask));
        let (net, roi) = net_of(ask, bid, &NetOpts { fees, ..NetOpts::default() });
        Trade { bid, ask, net, roi }
    });
    Snap { best, mid, spread, change, asks: Side::of(&book.sells, book.sell_orders), bids: Side::of(&book.buys, book.buy_orders), trade }
}

/// the price range the depth chart covers: far enough to take in the first levels on both sides, never past 35 % of the middle, and padded
pub fn window(s: &Snap) -> Option<(f64, f64)> {
    let mid = s.mid.or(s.best.sell).or(s.best.buy)?;
    let reach = |side: &Side| side.levels.get(7.min(side.levels.len().saturating_sub(1))).map(|l| (l.price - mid).abs() / mid);
    let w = reach(&s.asks).into_iter().chain(reach(&s.bids)).fold(0.0f64, f64::max);
    let w = (w * 1.1).clamp(0.02, 0.35);
    Some((mid * (1.0 - w), mid * (1.0 + w)))
}

/// a hub's book as the walks take it: orders that can only be taken in lots (a minimum volume above one) are left out, because a pooled
/// level cannot say which lots a walk may take. The depth is a floor, never more than one transaction could fill.
pub fn walkable(orders: &[MarketOrder], station: Option<u64>) -> (Vec<DepthLevel>, Vec<DepthLevel>) {
    let rows: Vec<Resting> = orders.iter().filter(|o| o.min_volume <= 1).map(resting).collect();
    let b = to_book(&rows, station.map(loc));
    (b.sells, b.buys)
}

/// buy from one hub's asks and sell into another's bids for as long as it pays, hitting the book on both legs: the lane's net, before the
/// freight and the trip
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub from: usize,
    pub to: usize,
    pub walk: ArbWalk,
}

pub fn lanes(books: &[Option<(Vec<DepthLevel>, Vec<DepthLevel>)>], fees: &Fees) -> Vec<Lane> {
    let mut out = Vec::new();
    for (from, a) in books.iter().enumerate() {
        for (to, b) in books.iter().enumerate() {
            let (Some((asks, _)), Some((_, bids))) = (a, b) else { continue };
            if from == to {
                continue;
            }
            let walk = walk_arb(asks, bids, fees, &ArbOpts::default());
            if walk.qty > 0.0 {
                out.push(Lane { from, to, walk });
            }
        }
    }
    out.sort_by(|a, b| b.walk.net.total_cmp(&a.walk.net));
    out
}

/// what the daily history says
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub days: usize,
    /// the last completed day's average
    pub last: f64,
    pub avg7: f64,
    pub avg30: f64,
    pub high30: f64,
    pub low30: f64,
    /// units traded a day, over the last 30
    pub volume30: f64,
}

/// the days in date order, oldest first (ESI sends them so; a stand-in might not)
pub fn ordered(days: &[HistoryDay]) -> Vec<HistoryDay> {
    let mut v = days.to_vec();
    v.sort_by(|a, b| a.date.cmp(&b.date));
    v
}

pub fn stats(days: &[HistoryDay]) -> Option<Stats> {
    let last = days.last()?;
    let mean = |n: usize, f: fn(&HistoryDay) -> f64| {
        let tail = &days[days.len().saturating_sub(n)..];
        tail.iter().map(f).sum::<f64>() / tail.len() as f64
    };
    let tail = &days[days.len().saturating_sub(30)..];
    Some(Stats {
        days: days.len(),
        last: last.average,
        avg7: mean(7, |d| d.average),
        avg30: mean(30, |d| d.average),
        high30: tail.iter().map(|d| d.highest).fold(f64::MIN, f64::max),
        low30: tail.iter().map(|d| d.lowest).fold(f64::MAX, f64::min),
        volume30: mean(30, |d| d.volume as f64),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(buy: bool, price: f64, units: u64, at: u64) -> MarketOrder {
        MarketOrder {
            order_id: 0,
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
    const FEES: Fees = Fees { sales: 0.03375, broker: 0.015 };

    fn book() -> Vec<MarketOrder> {
        vec![
            order(false, 5.0, 100, JITA),
            order(false, 5.1, 50, JITA),
            order(false, 5.1, 25, JITA),
            order(false, 4.0, 9999, 60008494), // a cheaper ask in another station: not Jita's
            order(true, 4.9, 80, JITA),
            order(true, 4.8, 40, JITA),
            order(true, 6.0, 7, 60008494),
        ]
    }

    #[test]
    fn a_book_is_read_at_its_station_and_its_numbers_check_by_hand() {
        let s = snap(&book(), Some(JITA), &[], FEES);
        assert_eq!((s.best.sell, s.best.buy), (Some(5.0), Some(4.9)));
        assert_eq!(s.mid, Some(4.95));
        assert!((s.spread.unwrap() - 0.02).abs() < 1e-12, "(5.0 - 4.9) / 5.0");
        assert_eq!(s.change, None, "no history, no change");
        // asks pool by price, cheapest first, with what it costs to buy down to each
        assert_eq!(s.asks.levels.iter().map(|l| (l.price, l.units, l.cum_units)).collect::<Vec<_>>(), vec![(5.0, 100.0, 100.0), (5.1, 75.0, 175.0)]);
        assert_eq!(s.asks.orders, 3);
        assert!((s.asks.levels[1].cum_isk - (500.0 + 75.0 * 5.1)).abs() < 1e-9);
        assert_eq!(s.bids.levels.iter().map(|l| l.price).collect::<Vec<_>>(), vec![4.9, 4.8], "dearest bid first");
        assert_eq!((s.bids.units(), s.asks.units()), (120.0, 175.0));
        // a flip is one tick over the bid and one under the ask; after 3.375 % tax and 1.5 % broker on both ends it loses money here
        let t = s.trade.unwrap();
        assert_eq!((t.bid, t.ask), (4.91, 4.99));
        let cost = 4.91 * 1.015;
        assert!((t.net - (4.99 * (1.0 - 0.03375 - 0.015) - cost)).abs() < 1e-12);
        assert!((t.roi - t.net / cost).abs() < 1e-12 && t.net < 0.0);
    }

    #[test]
    fn without_a_station_the_whole_region_is_the_book() {
        let s = snap(&book(), None, &[], FEES);
        assert_eq!((s.best.sell, s.best.buy), (Some(4.0), Some(6.0)), "crossed: that is what a region's book looks like");
        assert_eq!(s.asks.orders, 4);
    }

    #[test]
    fn an_empty_side_is_not_a_zero() {
        let only_asks: Vec<MarketOrder> = book().into_iter().filter(|o| !o.is_buy_order).collect();
        let s = snap(&only_asks, Some(JITA), &[5.5], FEES);
        assert_eq!((s.best.sell, s.best.buy, s.mid, s.spread, s.trade), (Some(5.0), None, None, None, None));
        assert!(s.bids.levels.is_empty() && s.bids.units() == 0.0 && s.bids.isk() == 0.0);
        // the change is the quote's: with no bid the middle falls back to the last average
        assert!(s.change.is_some());
        let none = snap(&[], Some(JITA), &[], FEES);
        assert_eq!((none.best.sell, none.best.buy, none.mid, none.trade), (None, None, None, None));
        assert_eq!(window(&none), None);
    }

    #[test]
    fn the_change_is_the_quotes_against_the_last_completed_day() {
        let s = snap(&book(), Some(JITA), &[4.0, 4.5], FEES);
        // mid 4.95 against the last average 4.5
        assert!((s.change.unwrap() - (4.95 - 4.5) / 4.5 * 100.0).abs() < 1e-9);
    }

    #[test]
    fn units_to_a_price_count_the_levels_up_to_it() {
        let s = snap(&book(), Some(JITA), &[], FEES);
        assert_eq!(s.asks.units_to(4.99, true), 0.0);
        assert_eq!(s.asks.units_to(5.0, true), 100.0);
        assert_eq!(s.asks.units_to(5.05, true), 100.0);
        assert_eq!(s.asks.units_to(9.0, true), 175.0);
        assert_eq!(s.bids.units_to(5.0, false), 0.0);
        assert_eq!(s.bids.units_to(4.9, false), 80.0);
        assert_eq!(s.bids.units_to(4.0, false), 120.0);
    }

    #[test]
    fn the_chart_window_is_bounded_and_centred_on_the_middle() {
        let s = snap(&book(), Some(JITA), &[], FEES);
        let (lo, hi) = window(&s).unwrap();
        let mid = 4.95;
        assert!(lo < 4.8 && hi > 5.1, "both ends of the book are inside: {lo} {hi}");
        assert!((mid - lo) / mid >= 0.02 - 1e-12 && (hi - mid) / mid <= 0.35 + 1e-12);
        assert!(((mid - lo) - (hi - mid)).abs() < 1e-9, "centred");
        // a far order does not stretch it past 35 %
        let mut far = book();
        far.push(order(false, 50.0, 1, JITA));
        for i in 0..8 {
            far.push(order(false, 6.0 + i as f64, 1, JITA));
        }
        let (lo, hi) = window(&snap(&far, Some(JITA), &[], FEES)).unwrap();
        assert!(((hi - 4.95) / 4.95 - 0.35).abs() < 1e-9 && lo > 0.0);
    }

    #[test]
    fn the_window_reaches_the_eighth_level_and_is_never_tighter_than_two_percent() {
        // ten asks from 5.0 to 5.9 and one bid: the middle is 4.95 and the eighth ask (5.7) sets the reach, with a tenth to spare
        let mut o: Vec<MarketOrder> = (0..10).map(|i| order(false, 5.0 + i as f64 * 0.1, 1, JITA)).collect();
        o.push(order(true, 4.9, 1, JITA));
        let (lo, hi) = window(&snap(&o, Some(JITA), &[], FEES)).unwrap();
        let w = (5.7 - 4.95) / 4.95 * 1.1;
        assert!((lo - 4.95 * (1.0 - w)).abs() < 1e-9 && (hi - 4.95 * (1.0 + w)).abs() < 1e-9, "{lo} {hi}");
        // a book packed within a tenth of a percent still gets two percent either side, or the chart would be one column
        let tight = vec![order(false, 100.00, 1, JITA), order(false, 100.01, 1, JITA), order(true, 99.99, 1, JITA), order(true, 99.98, 1, JITA)];
        let (lo, hi) = window(&snap(&tight, Some(JITA), &[], FEES)).unwrap();
        let mid = 99.995; // between the best ask, 100.00, and the best bid, 99.99
        assert!(((mid - lo) / mid - 0.02).abs() < 1e-9 && ((hi - mid) / mid - 0.02).abs() < 1e-9, "{lo} {hi}");
    }

    #[test]
    fn lanes_are_best_first_and_never_run_from_a_hub_to_itself() {
        // Jita's own book is crossed (it asks 100 and bids 150): a walk against itself would pay, and is not a lane
        let jita = vec![order(false, 100.0, 10, JITA), order(true, 150.0, 10, JITA)];
        let amarr = vec![order(true, 130.0, 10, 60008494), order(false, 200.0, 10, 60008494)];
        let hek = vec![order(true, 120.0, 10, 60005686)];
        let books = vec![Some(walkable(&jita, Some(JITA))), Some(walkable(&amarr, Some(60008494))), None, None, Some(walkable(&hek, Some(60005686)))];
        let ls = lanes(&books, &FEES);
        let pairs: Vec<(usize, usize)> = ls.iter().map(|l| (l.from, l.to)).collect();
        // Jita's asks sell into Amarr's bids (130) and Hek's (120); Amarr's asks (200) pay nowhere; nothing runs from a hub to itself
        assert_eq!(pairs, vec![(0, 1), (0, 4)], "best first, and no (0, 0)");
        assert!(ls[0].walk.net > ls[1].walk.net);
    }

    #[test]
    fn lanes_buy_at_one_hubs_asks_and_sell_at_anothers_bids_and_leave_lots_out() {
        let mut thin = book();
        thin[0].min_volume = 5; // a lot of five or more: not in a walk
        let (asks, _) = walkable(&thin, Some(JITA));
        assert_eq!(asks.iter().map(|l| (l.p, l.v)).collect::<Vec<_>>(), vec![(5.1, 75.0)]);
        let cheap = vec![order(false, 100.0, 10, JITA), order(false, 101.0, 10, JITA)];
        let dear = vec![order(true, 150.0, 8, 60008494), order(true, 120.0, 20, 60008494)];
        let books = vec![Some(walkable(&cheap, Some(JITA))), Some(walkable(&dear, Some(60008494))), None];
        let ls = lanes(&books, &FEES);
        assert_eq!(ls.len(), 1, "only Jita to Amarr pays; Amarr's asks are empty and the third hub is not loaded");
        let l = &ls[0];
        assert_eq!((l.from, l.to), (0, 1));
        // 8 units at 100 into 150, 2 more at 100 into 120, then 10 at 101 into 120: 120 * (1 - tax) - 101 still pays, so every ask is taken
        assert_eq!(l.walk.qty, 20.0);
        assert_eq!(
            l.walk.steps.iter().map(|s| (s.qty, s.buy, s.sell)).collect::<Vec<_>>(),
            vec![(8.0, 100.0, 150.0), (2.0, 100.0, 120.0), (10.0, 101.0, 120.0)]
        );
        assert_eq!(l.walk.limit, evo_market::ArbLimit::Asks);
        assert!(l.walk.net > 0.0 && (l.walk.proceeds - l.walk.capital - l.walk.freight - l.walk.net).abs() < 1e-9);
    }

    #[test]
    fn the_history_is_summed_over_its_last_days() {
        let day = |i: u32, avg: f64, vol: u64| HistoryDay {
            date: format!("2026-11-{i:02}"),
            average: avg,
            highest: avg + 1.0,
            lowest: avg - 1.0,
            order_count: 1,
            volume: vol,
        };
        let days: Vec<HistoryDay> = (1..=30).map(|i| day(i, i as f64, 100 * i as u64)).collect();
        let shuffled: Vec<HistoryDay> = days.iter().rev().cloned().collect();
        assert_eq!(ordered(&shuffled), days, "date order, oldest first");
        let s = stats(&days).unwrap();
        assert_eq!((s.days, s.last), (30, 30.0));
        assert_eq!(s.avg7, (24..=30).sum::<u32>() as f64 / 7.0);
        assert_eq!(s.avg30, 15.5);
        assert_eq!((s.high30, s.low30), (31.0, 0.0));
        assert_eq!(s.volume30, 1550.0);
        assert!(stats(&[]).is_none());
        // fewer than 30 days: what there is
        assert_eq!(stats(&days[27..]).unwrap().avg30, 29.0);
    }
}
