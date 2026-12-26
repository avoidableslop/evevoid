//! eve's own fitting engine, run by `tools/gen-fit.mjs` on hundreds of fits and pastes, replayed here: every figure the Rust engine makes
//! must be the one eve makes. Numbers are compared to a relative 1e-9 (the transcendental functions of V8 and of this machine's libm may
//! differ by an ulp); everything else, the shape of the answer included (a field that eve leaves out is left out), exactly.

use evo_fit::analyse;
use evo_fit::capsim::CapResult;
use evo_fit::data::FitDb;
use evo_fit::dogma::{FitInput, attr};
use evo_fit::fit::{Analysis, parse_fit};
use evo_fit::stats::{Dmg, Layer, Resists, UNIFORM, WeaponKind, WeaponStat};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn oracle() -> Value {
    serde_json::from_str(include_str!("fixtures/fit-oracle.json")).expect("the fixture is JSON")
}

/// a number the way the generator wrote it: a plain number, or one of three words for what JSON has no number for
fn num(x: f64) -> Value {
    if x.is_nan() {
        json!("NaN")
    } else if x == f64::INFINITY {
        json!("Infinity")
    } else if x == f64::NEG_INFINITY {
        json!("-Infinity")
    } else {
        json!(x)
    }
}

fn pair(u: (f64, f64)) -> Value {
    json!([num(u.0), num(u.1)])
}

fn res(r: &Resists) -> Value {
    json!({"em": num(r.em), "therm": num(r.therm), "kin": num(r.kin), "expl": num(r.expl)})
}

fn layer(l: &Layer) -> Value {
    json!({"hp": num(l.hp), "res": res(&l.res), "ehp": num(l.ehp)})
}

fn put(o: &mut Map<String, Value>, k: &str, v: Value) {
    o.insert(k.to_string(), v);
}

fn weapon(a: &Analysis, w: &WeaponStat) -> Value {
    let calc = &a.calc;
    let mut o = Map::new();
    let kind = match w.kind {
        WeaponKind::Turret => "turret",
        WeaponKind::Launcher => "launcher",
        WeaponKind::Drone => "drone",
        WeaponKind::Smartbomb => "smartbomb",
        WeaponKind::Bomb => "bomb",
        WeaponKind::Vorton => "vorton",
        WeaponKind::GuidedBomb => "guidedBomb",
        WeaponKind::Doomsday => "doomsday",
        WeaponKind::Breacher => "breacher",
        WeaponKind::Fighter => "fighter",
    };
    put(&mut o, "kind", json!(kind));
    // eve writes the index into `calc.modules` / `calc.drones`, or null
    put(&mut o, "mod", w.module.map_or(Value::Null, |m| json!(calc.modules.iter().position(|x| *x == m))));
    put(&mut o, "drone", w.drone.map_or(Value::Null, |d| json!(calc.drones.iter().position(|x| *x == d))));
    put(&mut o, "typeId", json!(w.type_id));
    put(&mut o, "name", json!(w.name));
    put(&mut o, "charge", json!(w.charge));
    put(&mut o, "count", num(w.count));
    put(&mut o, "shot", json!(w.shot.iter().map(|x| num(*x)).collect::<Vec<_>>()));
    put(&mut o, "cycle", num(w.cycle));
    put(&mut o, "dps", num(w.dps));
    put(&mut o, "sustained", num(w.sustained));
    put(&mut o, "volley", num(w.volley));
    if let Some((s, m)) = w.spool {
        put(&mut o, "spool", json!([num(s), num(m)]));
    }
    put(&mut o, "opt", num(w.opt));
    put(&mut o, "fall", num(w.fall));
    put(&mut o, "track", num(w.track));
    put(&mut o, "optSig", num(w.opt_sig));
    if let Some(m) = &w.missile {
        let mut x = Map::new();
        put(&mut x, "vel", num(m.vel));
        put(&mut x, "range", num(m.range));
        put(&mut x, "cloud", num(m.cloud));
        put(&mut x, "aoeVel", num(m.aoe_vel));
        put(&mut x, "drf", num(m.drf));
        put(&mut x, "delay", num(m.delay));
        put(&mut x, "mass", num(m.mass));
        put(&mut x, "agi", num(m.agi));
        if let Some(f) = m.fof {
            put(&mut x, "fof", num(f));
        }
        put(&mut o, "missile", Value::Object(x));
    }
    if w.pure {
        put(&mut o, "pure", json!(true));
    }
    if let Some(b) = w.blast {
        put(&mut o, "blast", num(b));
    }
    if let Some(d) = &w.dd {
        put(&mut o, "dd", json!({"single": d.single, "titan": d.titan, "sig": num(d.sig), "range": num(d.range), "pulses": num(d.pulses)}));
    }
    if let Some(b) = &w.breacher {
        put(&mut o, "breacher", json!({"abs": num(b.abs), "rel": num(b.rel), "ticks": num(b.ticks)}));
    }
    if let Some(f) = &w.fighter {
        let mut x = Map::new();
        put(&mut x, "prefix", json!(f.prefix));
        put(&mut x, "bomb", json!(f.bomb));
        put(&mut x, "speed", num(f.speed));
        put(&mut x, "radius", num(f.radius));
        put(&mut x, "opt", num(f.opt));
        put(&mut x, "fall", num(f.fall));
        put(&mut x, "er", num(f.er));
        put(&mut x, "ev", num(f.ev));
        put(&mut x, "drf", num(f.drf));
        if let Some(r) = &f.resist {
            put(&mut x, "resist", json!(r));
        }
        put(&mut o, "fighter", Value::Object(x));
    }
    if let Some(s) = w.drone_speed {
        put(&mut o, "droneSpeed", num(s));
    }
    if let Some(r) = w.radius {
        put(&mut o, "radius", num(r));
    }
    put(&mut o, "capPerCycle", num(w.cap_per_cycle));
    put(&mut o, "active", json!(w.active));
    Value::Object(o)
}

fn opt(x: Option<f64>) -> Value {
    x.map_or(Value::Null, num)
}

fn capsim(c: &CapResult) -> Value {
    json!({"stable": c.stable, "pct": num(c.pct), "lasts": opt(c.lasts), "emptyAt": opt(c.empty_at), "minPct": num(c.min_pct)})
}

/// what eve's generator dumps of an analysis, in its shape
fn dump(a: &Analysis) -> Value {
    let s = &a.stats;
    let calc = &a.calc;
    let r = &s.res;
    let cycles: Vec<Value> = s
        .cap
        .cycles
        .iter()
        .map(|c| {
            let mut o = Map::new();
            put(&mut o, "name", json!(c.name));
            put(&mut o, "effect", json!(c.effect));
            put(&mut o, "dur", num(c.dur));
            put(&mut o, "cap", num(c.cap));
            put(&mut o, "rep", num(c.rep));
            if let Some(l) = c.layer {
                put(
                    &mut o,
                    "layer",
                    json!(match l {
                        evo_fit::stats::LayerKind::Shield => "shield",
                        evo_fit::stats::LayerKind::Armor => "armor",
                        evo_fit::stats::LayerKind::Hull => "hull",
                    }),
                );
            }
            put(&mut o, "mag", num(c.mag));
            put(&mut o, "reload", num(c.reload));
            put(&mut o, "avg", num(c.avg));
            put(&mut o, "delay", num(c.delay));
            put(&mut o, "mod", json!(calc.modules.iter().position(|x| *x == c.module)));
            Value::Object(o)
        })
        .collect();
    let mut nav = Map::new();
    for (k, v) in [
        ("speed", s.nav.speed),
        ("speedProp", s.nav.speed_prop),
        ("mass", s.nav.mass),
        ("massProp", s.nav.mass_prop),
        ("align", s.nav.align),
        ("alignProp", s.nav.align_prop),
        ("sig", s.nav.sig),
        ("sigProp", s.nav.sig_prop),
        ("warp", s.nav.warp),
        ("maxWarpDist", s.nav.max_warp_dist),
    ] {
        put(&mut nav, k, num(v));
    }
    if let Some(p) = &s.nav.prop {
        put(&mut nav, "prop", json!(p));
    }
    let t = &s.tgt;
    let m = &a.m;
    json!({
        "res": {
            "cpu": pair(r.cpu), "pg": pair(r.pg), "cal": pair(r.cal), "bw": pair(r.bw), "bay": pair(r.bay),
            "slots": {"high": pair(r.slots.high), "mid": pair(r.slots.mid), "low": pair(r.slots.low), "rig": pair(r.slots.rig), "sub": pair(r.slots.sub)},
            "turrets": pair(r.turrets), "launchers": pair(r.launchers),
            "maxDrones": num(r.max_drones), "droneRange": num(r.drone_range),
            "fighters": {
                "tubes": pair(r.fighters.tubes), "light": pair(r.fighters.light), "support": pair(r.fighters.support),
                "heavy": pair(r.fighters.heavy), "bay": pair(r.fighters.bay), "squadrons": num(r.fighters.squadrons),
            },
        },
        "def": {
            "shield": layer(&s.def.shield), "armor": layer(&s.def.armor), "hull": layer(&s.def.hull), "ehp": num(s.def.ehp),
            "shieldRegenPeak": num(s.def.shield_regen_peak), "shieldRegenAvg25": num(s.def.shield_regen_avg25),
            "rep": {"shield": num(s.def.rep_shield), "armor": num(s.def.rep_armor), "hull": num(s.def.rep_hull)},
            "capPerSecRep": num(s.def.cap_per_sec_rep),
        },
        "cap": {"capacity": num(s.cap.capacity), "rechargeT": num(s.cap.recharge_t), "peakRegen": num(s.cap.peak_regen), "use": num(s.cap.use_), "cycles": cycles},
        "capsim": capsim(&a.cap),
        "nav": Value::Object(nav),
        "tgt": {
            "range": num(t.range), "scanRes": num(t.scan_res), "locks": num(t.locks), "probeSize": opt(t.probe_size),
            "sensor": {"type": t.sensor.0.word(), "v": num(t.sensor.1)},
            "lock0": num(t.lock_time(0.0)), "lock100": num(t.lock_time(100.0)), "lock400": num(t.lock_time(400.0)),
        },
        "off": {
            "dps": num(s.off.dps), "volley": num(s.off.volley), "sustained": num(s.off.sustained),
            "weapons": s.off.weapons.iter().map(|w| weapon(a, w)).collect::<Vec<_>>(),
        },
        "m": {
            "dps": num(m.dps), "volley": num(m.volley), "sustained": num(m.sustained), "ehp": num(m.ehp),
            "shieldEhp": num(m.shield_ehp), "armorEhp": num(m.armor_ehp), "hullEhp": num(m.hull_ehp), "repEhps": num(m.rep_ehps),
            "speed": num(m.speed), "speedProp": num(m.speed_prop), "align": num(m.align), "sig": num(m.sig),
            "cpu": num(m.cpu), "cpuMax": num(m.cpu_max), "pg": num(m.pg), "pgMax": num(m.pg_max),
            "capStable": m.cap_stable, "capPct": num(m.cap_pct), "capLasts": opt(m.cap_lasts),
            "lockRange": num(m.lock_range), "scanRes": num(m.scan_res),
        },
    })
}

/// the attributes of the hull and of every fitted item, each as the evaluator makes it
fn attrs(a: &Analysis) -> Value {
    let calc = &a.calc;
    let of = |it: usize| -> Value {
        let mut o = Map::new();
        for k in calc.items[it].base.keys() {
            put(&mut o, &k.to_string(), num(calc.get(it, *k)));
        }
        Value::Object(o)
    };
    let ch = |m: usize| calc.items[m].other;
    let pilot: Map<String, Value> = [9, 37, 76, 192, 212, 352, 458, attr::RIGS].iter().map(|k| (k.to_string(), num(calc.get(calc.char_, *k)))).collect();
    json!({
        "ship": of(calc.ship),
        "char": pilot,
        "mods": calc.modules.iter().map(|m| json!({
            "type": calc.items[*m].type_id,
            "attrs": of(*m),
            "charge": ch(*m).map_or(Value::Null, |c| json!({"type": calc.items[c].type_id, "attrs": of(c)})),
        })).collect::<Vec<_>>(),
        "drones": calc.drones.iter().map(|d| json!({"type": calc.items[*d].type_id, "attrs": of(*d)})).collect::<Vec<_>>(),
    })
}

/// where two values differ, as a path and the two; none when they agree
fn diff(path: &str, want: &Value, got: &Value) -> Option<String> {
    match (want, got) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            same(a, b).then_some(()).map_or_else(|| Some(format!("{path}: want {a:?}, got {b:?}")), |_| None)
        }
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in a {
                match b.get(k) {
                    Some(g) => {
                        if let Some(d) = diff(&format!("{path}.{k}"), v, g) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{path}.{k}: want {v}, missing")),
                }
            }
            b.keys().find(|k| !a.contains_key(*k)).map(|k| format!("{path}.{k}: not in eve's answer, got {}", b[k]))
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: want {} items, got {}", a.len(), b.len()));
            }
            a.iter().zip(b).enumerate().find_map(|(i, (x, y))| diff(&format!("{path}[{i}]"), x, y))
        }
        _ => (want != got).then(|| format!("{path}: want {want}, got {got}")),
    }
}

fn same(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()) || (a - b).abs() < 1e-12
}

#[test]
fn every_analysis_is_the_one_eve_makes() {
    let db = FitDb::get();
    let fx = oracle();
    let cases = fx["analysis"].as_array().unwrap();
    assert!(cases.len() >= 500, "{} fits", cases.len());
    let mut bad: Vec<String> = vec![];
    for (i, c) in cases.iter().enumerate() {
        let input: FitInput = serde_json::from_value(c["input"].clone()).unwrap_or_else(|e| panic!("fit {i}: input does not read: {e}"));
        let profile: Dmg = c.get("profile").map_or(UNIFORM, |p| {
            let v: Vec<f64> = p.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
            [v[0], v[1], v[2], v[3]]
        });
        let a = analyse(db, &input, &profile, 7200.0);
        if let Some(d) = diff(&format!("fit {i} ({})", db.name(input.ship)), &c["out"], &dump(&a)) {
            bad.push(d);
        }
        if let Some(want) = c.get("attrs")
            && let Some(d) = diff(&format!("fit {i} attrs"), want, &attrs(&a))
        {
            bad.push(d);
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} fits differ from eve's engine; the first ones:\n{}",
        bad.len(),
        cases.len(),
        bad.iter().take(25).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn every_paste_reads_as_eve_reads_it() {
    let db = FitDb::get();
    let fx = oracle();
    let pastes = fx["pastes"].as_array().unwrap();
    assert!(pastes.len() >= 400, "{} pastes", pastes.len());
    let mut bad: Vec<String> = vec![];
    for (i, p) in pastes.iter().enumerate() {
        let text = p["text"].as_str().unwrap();
        let got = parse_fit(db, text);
        match (&p["out"], got) {
            (Value::Null, None) => {}
            (Value::Null, Some(g)) => bad.push(format!("paste {i}: eve reads nothing, got {} {:?}", g.ship_name, text)),
            (_, None) => bad.push(format!("paste {i}: eve reads a fit, got nothing: {text:?}")),
            (want, Some(g)) => {
                let got = json!({
                    "input": serde_json::to_value(&g.input).unwrap(),
                    "name": g.name,
                    "shipName": g.ship_name,
                    "unknown": g.unknown,
                    "cargo": g.cargo.iter().map(|(t, q)| json!({"type": t, "qty": num(*q)})).collect::<Vec<_>>(),
                });
                if let Some(d) = diff(&format!("paste {i} {text:?}"), want, &got) {
                    bad.push(d);
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} pastes differ from eve's reader; the first ones:\n{}",
        bad.len(),
        pastes.len(),
        bad.iter().take(25).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn names_resolve_as_eve_resolves_them() {
    let db = FitDb::get();
    let fx = oracle();
    let names = fx["byName"].as_array().unwrap();
    assert!(names.len() >= 200);
    for n in names {
        let (name, want) = (n[0].as_str().unwrap(), n[1].as_u64());
        assert_eq!(db.by_name(name).map(u64::from), want, "{name:?}");
    }
}

#[test]
fn charges_that_fit_are_the_ones_eve_lists() {
    let db = FitDb::get();
    let fx = oracle();
    let lists = fx["charges"].as_array().unwrap();
    assert!(lists.len() >= 400);
    for l in lists {
        let m = l["module"].as_u64().unwrap() as u32;
        let want: BTreeSet<u32> = l["charges"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u32).collect();
        let got: BTreeSet<u32> = db.charges_for(m).into_iter().collect();
        assert_eq!(got, want, "charges of {} ({m})", db.name(m));
    }
}

#[test]
fn slots_are_the_ones_eve_gives() {
    let db = FitDb::get();
    let fx = oracle();
    let slots = fx["slots"].as_array().unwrap();
    assert!(slots.len() >= 500);
    for s in slots {
        let id = s[0].as_u64().unwrap() as u32;
        let got = db.slot_of(id).map(|s| s.word());
        assert_eq!(got, s[1].as_str(), "{} ({id})", db.name(id));
    }
}
