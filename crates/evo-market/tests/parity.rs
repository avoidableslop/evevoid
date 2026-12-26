//! Replays what eve's own `market.ts` and `depth.ts` answered (`tools/gen-market.mjs` runs them and writes the fixture) and demands
//! the same numbers, to the last bit.

use evo_market::*;
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/market-oracle.json")).expect("the market fixture")
}

/// a JSON number, or one of the strings the generator uses for what JSON cannot carry
fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().expect("a finite number"),
        Value::String(s) => match s.as_str() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            other => panic!("not a number: {other}"),
        },
        other => panic!("not a number: {other}"),
    }
}

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(num(v)) }
}

fn same(got: f64, want: f64, what: &str) {
    assert!(got == want || (got.is_nan() && want.is_nan()), "{what}: got {got:?}, eve says {want:?}");
}

fn field(v: &Value, k: &str) -> f64 {
    num(&v[k])
}

fn fees_of(v: &Value) -> Fees {
    Fees { sales: field(v, "sales"), broker: field(v, "broker") }
}

fn profile(v: &Value) -> FeeProfile {
    FeeProfile {
        accounting: field(v, "accounting"),
        broker_relations: field(v, "brokerRelations"),
        advanced_broker: field(v, "advancedBroker"),
        faction_standing: field(v, "factionStanding"),
        corp_standing: field(v, "corpStanding"),
        structure_owner_pct: opt(&v["structureOwnerPct"]),
    }
}

fn orders(v: &Value) -> Vec<Order> {
    v.as_array()
        .expect("orders")
        .iter()
        .map(|o| Order { is_buy_order: o["is_buy_order"].as_bool().expect("flag"), price: field(o, "price"), location_id: o["location_id"].as_i64() })
        .collect()
}

fn levels(v: &Value) -> Vec<DepthLevel> {
    v.as_array().expect("levels").iter().map(|l| DepthLevel { p: field(l, "p"), v: field(l, "v") }).collect()
}

#[test]
fn constants_and_defaults_are_eves() {
    let f = fixture();
    let c = &f["constants"];
    same(SALES_TAX_BASE, field(c, "SALES_TAX_BASE"), "SALES_TAX_BASE");
    same(BROKER_FEE_BASE, field(c, "BROKER_FEE_BASE"), "BROKER_FEE_BASE");
    same(STRUCTURE_SCC_BROKER, field(c, "STRUCTURE_SCC_BROKER"), "STRUCTURE_SCC_BROKER");
    same(MIN_BROKER_ISK, field(c, "MIN_BROKER_ISK"), "MIN_BROKER_ISK");
    assert_eq!(DEFAULT_FEE_PROFILE, profile(&c["DEFAULT_FEE_PROFILE"]));
    let d = Fees::default();
    same(d.sales, field(c, "SALES_TAX"), "SALES_TAX");
    same(d.broker, field(c, "BROKER_FEE"), "BROKER_FEE");
    assert_eq!(d, fees_of(&f["default_fees"]));
}

#[test]
fn fee_profiles_give_eves_rates() {
    for (i, c) in fixture()["fee_profiles"].as_array().unwrap().iter().enumerate() {
        let p = profile(&c["in"]);
        same(sales_tax_rate(p.accounting), field(c, "sales_tax_rate"), &format!("profile {i} sales tax"));
        same(broker_fee_rate(&p), field(c, "broker_fee_rate"), &format!("profile {i} broker fee"));
        let f = fees_for(&p);
        same(f.sales, field(&c["fees"], "sales"), &format!("profile {i} fees.sales"));
        same(f.broker, field(&c["fees"], "broker"), &format!("profile {i} fees.broker"));
    }
}

#[test]
fn broker_and_relist_fees() {
    let f = fixture();
    for (i, c) in f["broker_isk"].as_array().unwrap().iter().enumerate() {
        same(broker_fee_isk(field(c, "value"), field(c, "pct")), field(c, "out"), &format!("broker_isk {i}"));
    }
    for (i, c) in f["relist"].as_array().unwrap().iter().enumerate() {
        // eve's default for a missing level is 0
        let adv = opt(&c["adv"]).unwrap_or(0.0);
        same(relist_fee(field(c, "new"), field(c, "old"), field(c, "pct"), adv), field(c, "out"), &format!("relist {i}"));
    }
}

#[test]
fn trade_arithmetic() {
    let f = fixture();
    for (i, c) in f["net_of"].as_array().unwrap().iter().enumerate() {
        let o = &c["opts"];
        let mut opts = NetOpts::default();
        if let Some(b) = o["buyPlaced"].as_bool() {
            opts.buy_placed = b;
        }
        if let Some(b) = o["sellPlaced"].as_bool() {
            opts.sell_placed = b;
        }
        if o.get("fees").is_some() {
            opts.fees = fees_of(&o["fees"]);
        }
        let (net, pct) = net_of(field(c, "sell"), field(c, "buy"), &opts);
        same(net, field(&c["out"], "net"), &format!("net_of {i} net"));
        same(pct, field(&c["out"], "netPct"), &format!("net_of {i} pct"));
    }
    for (i, c) in f["proceeds_cost"].as_array().unwrap().iter().enumerate() {
        let (fees, flag) = (fees_of(&c["fees"]), c["flag"].as_bool().unwrap());
        same(sale_proceeds(field(c, "gross"), &fees, flag), field(c, "proceeds"), &format!("proceeds {i}"));
        same(purchase_cost(field(c, "gross"), &fees, flag), field(c, "cost"), &format!("cost {i}"));
    }
    for c in f["injector"].as_array().unwrap() {
        same(injector_sp(field(c, "nominal"), field(c, "total")), field(c, "out"), &format!("injector {c}"));
    }
}

#[test]
fn the_price_grid() {
    let ticks = fixture()["ticks"].as_array().unwrap().clone();
    assert!(ticks.len() > 500);
    for c in &ticks {
        let p = field(c, "p");
        same(price_tick(p), field(c, "tick"), &format!("price_tick({p})"));
        same(outbid_price(p), field(c, "outbid"), &format!("outbid_price({p})"));
        same(undercut_price(p), field(c, "undercut"), &format!("undercut_price({p})"));
    }
}

#[test]
fn best_prices_and_the_quote() {
    let f = fixture();
    for (i, c) in f["books"].as_array().unwrap().iter().enumerate() {
        let (o, station) = (orders(&c["orders"]), c["station"].as_i64());
        let b = book_best(&o, station);
        same(b.sell, field(&c["best"], "sell"), &format!("book {i} sell"));
        same(b.buy, field(&c["best"], "buy"), &format!("book {i} buy"));
        let n = book_best_or_null(&o, station);
        assert_eq!((n.sell, n.buy), (opt(&c["best_or_null"]["sell"]), opt(&c["best_or_null"]["buy"])), "book {i} or_null");
    }
    for (i, c) in f["quotes"].as_array().unwrap().iter().enumerate() {
        let hist: Vec<f64> = c["hist"].as_array().unwrap().iter().map(|h| field(h, "average")).collect();
        let q = tick_quote(&orders(&c["orders"]), &hist, opt(&c["ref"]), c["station"].as_i64());
        same(q.mid, field(&c["out"], "mid"), &format!("quote {i} mid"));
        same(q.ch, field(&c["out"], "ch"), &format!("quote {i} ch"));
    }
}

fn limit_of(s: &str) -> ArbLimit {
    match s {
        "margin" => ArbLimit::Margin,
        "asks" => ArbLimit::Asks,
        "bids" => ArbLimit::Bids,
        "none" => ArbLimit::None,
        other => panic!("unknown limit {other}"),
    }
}

#[test]
fn walks_of_two_books() {
    let f = fixture();
    let walks = f["walks"].as_array().unwrap();
    let (mut moved, mut limits) = (0, std::collections::HashSet::new());
    for (i, c) in walks.iter().enumerate() {
        let o = &c["opts"];
        let opts = ArbOpts {
            buy_placed: o["buyPlaced"].as_bool().unwrap_or(false),
            sell_placed: o["sellPlaced"].as_bool().unwrap_or(false),
            min_margin: opt(&o["minMargin"]).unwrap_or(0.0),
            carry: opt(&o["carry"]).unwrap_or(0.0),
        };
        let w = walk_arb(&levels(&c["asks"]), &levels(&c["bids"]), &fees_of(&c["fees"]), &opts);
        let want = &c["out"];
        for (name, got) in [
            ("qty", w.qty),
            ("capital", w.capital),
            ("proceeds", w.proceeds),
            ("freight", w.freight),
            ("net", w.net),
            ("netPct", w.net_pct),
            ("avgBuy", w.avg_buy),
            ("avgSell", w.avg_sell),
        ] {
            same(got, field(want, name), &format!("walk {i} {name}"));
        }
        assert_eq!(w.limit, limit_of(want["limit"].as_str().unwrap()), "walk {i} limit");
        match (&w.stop, want.get("stop").filter(|s| !s.is_null())) {
            (None, None) => {}
            (Some(s), Some(t)) => {
                same(s.buy, field(t, "buy"), &format!("walk {i} stop.buy"));
                same(s.sell, field(t, "sell"), &format!("walk {i} stop.sell"));
            }
            (got, want) => panic!("walk {i} stop: got {got:?}, eve says {want:?}"),
        }
        let steps = want["steps"].as_array().unwrap();
        assert_eq!(w.steps.len(), steps.len(), "walk {i} steps");
        for (k, (s, t)) in w.steps.iter().zip(steps).enumerate() {
            for (name, got) in [("qty", s.qty), ("buy", s.buy), ("sell", s.sell), ("unit", s.unit), ("cumQty", s.cum_qty), ("cumNet", s.cum_net)] {
                same(got, field(t, name), &format!("walk {i} step {k} {name}"));
            }
        }
        moved += usize::from(w.qty > 0.0);
        limits.insert(format!("{:?}", w.limit));
    }
    // the fixture must exercise the whole machine, or this test proves little
    assert!(moved > 200, "only {moved} walks moved units");
    assert_eq!(limits.len(), 4, "every limit must occur: {limits:?}");
}

#[test]
fn trimmed_books() {
    for (i, c) in fixture()["trims"].as_array().unwrap().iter().enumerate() {
        let (asks, bids) = trim_for_arb(&levels(&c["asks"]), &levels(&c["bids"]));
        assert_eq!(asks, levels(&c["out"]["asks"]), "trim {i} asks");
        assert_eq!(bids, levels(&c["out"]["bids"]), "trim {i} bids");
    }
}

#[test]
fn books_pool_into_levels_as_eve_pools_them() {
    let f = fixture();
    let cases = f["to_books"].as_array().expect("to_books");
    assert!(cases.len() >= 400);
    for (i, c) in cases.iter().enumerate() {
        let orders: Vec<Resting> = c["orders"]
            .as_array()
            .expect("orders")
            .iter()
            .map(|o| Resting {
                is_buy_order: o["is_buy_order"].as_bool().expect("flag"),
                price: field(o, "price"),
                volume_remain: field(o, "volume_remain"),
                location_id: o["location_id"].as_i64().expect("a location"),
            })
            .collect();
        let got = to_book(&orders, c["station"].as_i64());
        let want = &c["out"];
        for (name, mine, theirs) in [("sells", &got.sells, &want["sells"]), ("buys", &got.buys, &want["buys"])] {
            let theirs = levels(theirs);
            assert_eq!(mine.len(), theirs.len(), "case {i}: {name} levels");
            for (a, b) in mine.iter().zip(&theirs) {
                same(a.p, b.p, &format!("case {i} {name} price"));
                same(a.v, b.v, &format!("case {i} {name} volume"));
            }
        }
        assert_eq!(got.sell_orders as f64, field(want, "sellOrders"), "case {i}: sell orders");
        assert_eq!(got.buy_orders as f64, field(want, "buyOrders"), "case {i}: buy orders");
    }
}
