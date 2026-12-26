//! The route engine against what eve's own `route-graph.ts` and `jump.ts` answered (`tools/gen-route.mjs` runs them and writes the fixture):
//! thousands of gate paths on the real map and on small made-up ones, hundreds of jump chains, the distances to the last bit, the names
//! as people type them.

use evo_route::gate::{Leg, Mode};
use evo_route::jump::{HULLS, Opts, dist_ly};
use evo_route::{Band, Galaxy, Sys, band};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/route-oracle.json")).expect("the fixture is JSON")
}

/// a number of the fixture: JSON has no NaN or infinity, so those are words
fn num(v: &Value) -> f64 {
    match v {
        Value::String(s) => match s.as_str() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            other => panic!("{other:?} is no number"),
        },
        n => n.as_f64().unwrap_or_else(|| panic!("{n} is no number")),
    }
}

fn opt(v: &Value) -> Option<f64> {
    (!v.is_null()).then(|| num(v))
}

/// the same number to the last bit, a missing one equal to a missing one (zero and its negative are one number to JSON)
fn same(got: f64, want: &Value) -> bool {
    let want = num(want);
    got == want || (got.is_nan() && want.is_nan())
}

fn id(v: &Value) -> u32 {
    v.as_u64().unwrap_or_else(|| panic!("{v} is no id")) as u32
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("{v} is no text"))
}

#[test]
fn the_fixture_is_rich_enough_to_prove_something() {
    let f = fixture();
    let s = &f["stats"];
    let at = |k: &str| s[k].as_u64().unwrap();
    assert!(at("gateRealFound") > 4000 && at("gateRealSafeDiffers") > 800, "{s}");
    assert!(at("gateSmallFound") > 9000 && at("gateSmallMaps") >= 300);
    assert!(at("jumpRealFound") > 300 && at("jumpSmallFound") > 300);
    assert!(at("namesFound") > 3000 && at("distances") > 4000);
    // the claims in the stats are what the rows hold
    assert_eq!(f["gates"].as_array().unwrap().len() as u64, at("gateReal"));
    assert_eq!(f["jumps"].as_array().unwrap().len() as u64, at("jumpReal"));
    assert_eq!(f["resolve"].as_array().unwrap().len() as u64, at("names"));
    // long chains and short ones, and the failures of every kind
    let all = f["jumps"].as_array().unwrap().iter().chain(f["space"].as_array().unwrap().iter().flat_map(|s| s["cases"].as_array().unwrap()));
    let reasons: std::collections::BTreeSet<&str> = all.clone().filter_map(|j| j["reason"].as_str()).collect();
    for want in ["invalid jump range", "check system names", "no midpoint within ", "hop limit exceeded — route too long"] {
        assert!(reasons.iter().any(|r| r.starts_with(want)), "no case ends in {want:?}");
    }
    // a chain of sixty jumps is found, one of sixty-one is not
    let jumps_of = |j: &&Value| j["legs"].as_array().unwrap().len();
    assert!(all.clone().any(|j| jumps_of(&j) == 60 && j["ok"].as_bool().unwrap()));
    assert!(all.clone().any(|j| j["reason"].as_str() == Some("hop limit exceeded — route too long")));
    let longest = f["jumps"].as_array().unwrap().iter().map(|j| j["legs"].as_array().unwrap().len()).max().unwrap();
    assert!(longest >= 6, "the longest chain on the real map is {longest}");
    let warns: usize = f["jumps"].as_array().unwrap().iter().map(|j| j["warnings"].as_array().unwrap().len()).sum();
    assert!(warns > 20);
}

#[test]
fn the_security_bands_are_eves_at_every_edge() {
    for row in fixture()["bands"].as_array().unwrap() {
        let got = match band(num(&row[0])) {
            Band::High => "hs",
            Band::Low => "ls",
            Band::Null => "ns",
        };
        assert_eq!(got, text(&row[1]), "security {}", row[0]);
    }
}

#[test]
fn the_five_hull_classes_are_eves() {
    let f = fixture();
    let rows = f["hulls"].as_array().unwrap();
    assert_eq!(rows.len(), HULLS.len());
    for (h, row) in HULLS.iter().zip(rows) {
        assert_eq!((h.id, h.name), (text(&row[0]), text(&row[1])));
        assert_eq!(h.base_ly.to_bits(), num(&row[2]).to_bits(), "{} range", h.id);
        assert_eq!(h.iso_per_ly.to_bits(), num(&row[3]).to_bits(), "{} isotopes a light-year", h.id);
        assert_eq!(h.fuel_mult.to_bits(), num(&row[4]).to_bits(), "{} fuel multiplier", h.id);
    }
}

#[test]
fn the_distance_is_eves_to_the_last_bit() {
    let f = fixture();
    let g = Galaxy::baked();
    for row in f["dist"].as_array().unwrap() {
        let (a, b) = (g.index_of(id(&row[0])).unwrap(), g.index_of(id(&row[1])).unwrap());
        let got = dist_ly(g.system(a), g.system(b));
        assert_eq!(got.to_bits(), num(&row[2]).to_bits(), "{} to {}", row[0], row[1]);
    }
    let at = |x: &Value, y: &Value, z: &Value| Sys { id: 0, name: String::new(), region: 0, sec: 0.0, x: num(x), y: num(y), z: num(z) };
    for row in f["hypot"].as_array().unwrap() {
        let (a, b) = (at(&row[0], &row[1], &row[2]), at(&row[3], &row[4], &row[5]));
        assert!(same(dist_ly(&a, &b), &row[6]), "{row}");
    }
}

#[test]
fn a_name_means_what_it_means_to_eve() {
    let g = Galaxy::baked();
    for row in fixture()["resolve"].as_array().unwrap() {
        let q = text(&row[0]);
        let got = g.resolve(q).map(|i| g.system(i).id);
        assert_eq!(got, row[1].as_u64().map(|v| v as u32), "{q:?}");
    }
}

fn mode(m: &str) -> Mode {
    if m == "shortest" { Mode::Shortest } else { Mode::Secure }
}

#[test]
fn gate_paths_on_the_real_map_are_eves() {
    let g = Galaxy::baked();
    for row in fixture()["gates"].as_array().unwrap() {
        let (f, t, m) = (text(&row["f"]), text(&row["t"]), text(&row["m"]));
        let ids: Vec<u32> = row["legs"].as_array().unwrap().iter().map(id).collect();
        let nums: Vec<usize> = match row.get("nums") {
            Some(n) => n.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect(),
            None => (0..ids.len()).collect(),
        };
        let what = format!("{f:?} to {t:?}, {m}");
        let (Some(a), Some(b)) = (g.resolve(f), g.resolve(t)) else {
            assert!(!row["ok"].as_bool().unwrap() && ids.is_empty(), "{what}: eve found a route between names it resolved and we did not");
            continue;
        };
        let r = g.find_gate_path(a, b, mode(m));
        assert_eq!(r.found, row["ok"].as_bool().unwrap(), "{what}");
        assert_eq!(r.jumps as u64, row["jumps"].as_u64().unwrap(), "{what}");
        assert_eq!(r.legs.iter().map(|l| g.system(l.system).id).collect::<Vec<_>>(), ids, "{what}");
        assert_eq!(r.legs.iter().map(|l| l.jumps).collect::<Vec<_>>(), nums, "{what}");
        assert_eq!(r.mode, mode(m));
    }
}

#[test]
fn gate_paths_on_small_made_up_maps_are_eves() {
    for (k, map) in fixture()["small"].as_array().unwrap().iter().enumerate() {
        let systems: Vec<Sys> = map["systems"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| Sys { id: id(&s[0]), name: format!("S{}", s[0]), region: 10000002, sec: num(&s[1]), x: 0.0, y: 0.0, z: 0.0 })
            .collect();
        let jumps: Vec<(u32, u32)> = map["jumps"].as_array().unwrap().iter().map(|j| (id(&j[0]), id(&j[1]))).collect();
        let g = Galaxy::new(systems, &jumps);
        for c in map["cases"].as_array().unwrap() {
            let (a, b) = (g.index_of(id(&c[0])).unwrap(), g.index_of(id(&c[1])).unwrap());
            let m = if c[2].as_u64() == Some(0) { Mode::Shortest } else { Mode::Secure };
            let r = g.find_gate_path(a, b, m);
            let what = format!("map {k}: {} to {}, {m:?}", c[0], c[1]);
            assert_eq!((r.found, r.jumps as u64), (c[3].as_bool().unwrap(), c[4].as_u64().unwrap()), "{what}");
            let ids: Vec<u32> = c[5].as_array().unwrap().iter().map(id).collect();
            assert_eq!(r.legs.iter().map(|l| g.system(l.system).id).collect::<Vec<_>>(), ids, "{what}");
            let nums: Vec<usize> = match c[6].as_array() {
                Some(n) => n.iter().map(|v| v.as_u64().unwrap() as usize).collect(),
                None => (0..ids.len()).collect(),
            };
            assert_eq!(r.legs, ids.iter().zip(&nums).map(|(i, &jumps)| Leg { system: g.index_of(*i).unwrap(), jumps }).collect::<Vec<_>>(), "{what}");
        }
    }
}

fn opts(v: &Value) -> Opts {
    Opts {
        jdc: opt(&v["jdc"]),
        jfc: opt(&v["jfc"]),
        iso_per_ly: opt(&v["iso"]),
        avoid_hs: v["avoid"].as_bool().unwrap(),
        fuel_mult: opt(&v["fuel"]),
        wait_out_cooldown: v["wait"].as_bool().unwrap(),
        regions: v["regions"].as_bool().unwrap(),
    }
}

fn check_plan(g: &Galaxy, row: &Value, what: &str) {
    let plan = g.plan_jump(text(&row["f"]), text(&row["t"]), num(&row["base"]), opts(&row["opts"]));
    assert_eq!(plan.found, row["ok"].as_bool().unwrap(), "{what}");
    assert_eq!(plan.reason.as_deref(), row["reason"].as_str(), "{what}");
    let legs = row["legs"].as_array().unwrap();
    assert_eq!(plan.legs.len(), legs.len(), "{what}: the number of jumps");
    for (n, (got, want)) in plan.legs.iter().zip(legs).enumerate() {
        let at = format!("{what}, jump {n}");
        assert_eq!((g.system(got.from).id, g.system(got.to).id), (id(&want[0]), id(&want[1])), "{at}");
        for (name, x, w) in [
            ("ly", got.ly, &want[2]),
            ("isotopes", got.isotopes, &want[3]),
            ("cooldown", got.cooldown_min, &want[4]),
            ("fatigue", got.fatigue_after_min, &want[5]),
            ("from sec", got.from_sec, &want[6]),
            ("to sec", got.to_sec, &want[7]),
        ] {
            assert!(same(x, w), "{at}: {name} is {x}, eve has {w}");
        }
    }
    let t = &row["totals"];
    for (name, x, w) in [
        ("light-years", plan.total_ly, &t[0]),
        ("isotopes", plan.total_isotopes, &t[1]),
        ("cooldown", plan.total_cooldown_min, &t[2]),
        ("fatigue", plan.final_fatigue_min, &t[3]),
        ("range", plan.range_ly, &t[4]),
    ] {
        assert!(same(x, w), "{what}: total {name} is {x}, eve has {w}");
    }
    assert_eq!(plan.warnings, row["warnings"].as_array().unwrap().iter().map(|w| text(w).to_string()).collect::<Vec<_>>(), "{what}");
}

#[test]
fn jump_chains_on_the_real_map_are_eves() {
    let g = Galaxy::baked();
    for (k, row) in fixture()["jumps"].as_array().unwrap().iter().enumerate() {
        check_plan(g, row, &format!("real chain {k}: {} to {}", row["f"], row["t"]));
    }
}

#[test]
fn jump_chains_in_small_made_up_spaces_are_eves() {
    for (k, space) in fixture()["space"].as_array().unwrap().iter().enumerate() {
        let systems: Vec<Sys> = space["systems"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| Sys { id: id(&s[0]), name: text(&s[1]).to_string(), region: id(&s[2]), sec: num(&s[3]), x: num(&s[4]), y: num(&s[5]), z: num(&s[6]) })
            .collect();
        let g = Galaxy::new(systems, &[]);
        for (c, row) in space["cases"].as_array().unwrap().iter().enumerate() {
            check_plan(&g, row, &format!("space {k}, case {c}: {} to {}", row["f"], row["t"]));
        }
    }
}
