//! Replays what eve's own `formulas.ts`, `rigs.ts` and `depth-price.ts` answered, and the way `features/industry/index.tsx` composes them for
//! one job (`tools/gen-industry.mjs` runs all of it and writes the fixture), and demands the same numbers to the last bit.

use std::collections::HashMap;

use evo_industry::*;
use evo_market::{DepthLevel, Fees};
use evo_sde::Sde;
use evo_sde::industry::{Activity, Industry};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/industry-oracle.json")).expect("the industry fixture")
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
    assert!(got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan()), "{what}: got {got:?}, eve says {want:?}");
}

fn field(v: &Value, k: &str) -> f64 {
    num(&v[k])
}

fn activity(s: &str) -> Activity {
    match s {
        "manufacturing" => Activity::Manufacturing,
        "reaction" => Activity::Reaction,
        other => panic!("an activity called {other}"),
    }
}

fn structure(id: &str) -> &'static Structure {
    STRUCTURES.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("a structure called {id}"))
}

fn levels(v: &Value) -> Vec<DepthLevel> {
    v.as_array().expect("levels").iter().map(|l| DepthLevel { p: field(l, "p"), v: field(l, "v") }).collect()
}

fn book(v: &Value) -> Option<BookLevels> {
    (!v.is_null()).then(|| BookLevels { asks: levels(&v["asks"]), bids: levels(&v["bids"]) })
}

fn same_quote(got: Option<UnitQuote>, want: &Value, what: &str) {
    match (got, want.is_null()) {
        (None, true) => {}
        (Some(g), false) => {
            same(g.unit, field(want, "unit"), &format!("{what}: unit"));
            same(g.touch, field(want, "touch"), &format!("{what}: touch"));
            same(g.slip, field(want, "slip"), &format!("{what}: slip"));
            same(g.short, field(want, "short"), &format!("{what}: short"));
            assert_eq!(g.walked, want["walked"].as_bool().unwrap(), "{what}: walked");
        }
        (g, _) => panic!("{what}: got {g:?}, eve says {want}"),
    }
}

fn same_cost(got: &JobCost, want: &Value, what: &str) {
    for (g, k) in [
        (got.eiv, "eiv"),
        (got.system_cost_index, "systemCostIndex"),
        (got.structure_role_bonus_pct, "structureRoleBonusPct"),
        (got.sci_amount, "sciAmount"),
        (got.role_bonus_reduction, "roleBonusReduction"),
        (got.gross_cost, "grossCost"),
        (got.scc_amount, "sccAmount"),
        (got.facility_tax_amount, "facilityTaxAmount"),
        (got.alpha_tax_amount, "alphaTaxAmount"),
        (got.total_job_cost, "totalJobCost"),
    ] {
        same(g, field(want, k), &format!("{what}: {k}"));
    }
}

#[test]
fn the_fixture_is_the_size_the_generator_says() {
    let f = fixture();
    for (k, n) in f["counts"].as_object().unwrap() {
        assert_eq!(f[k].as_array().unwrap().len() as u64, n.as_u64().unwrap(), "{k}");
    }
    assert!(f["counts"]["jobs"].as_u64().unwrap() >= 200);
}

#[test]
fn material_quantities_are_eves() {
    for (i, c) in fixture()["material"].as_array().unwrap().iter().enumerate() {
        let adj = adjusted_material_quantity(field(c, "base"), field(c, "me"), field(c, "bonus"));
        same(adj, field(c, "adj"), &format!("case {i}: adjusted"));
        same(job_material_quantity(adj, field(c, "runs"), field(c, "per")), field(c, "qty"), &format!("case {i}: per job"));
        same(job_material_quantity(adj, field(c, "runs"), field(c, "runs")), field(c, "qtyWhole"), &format!("case {i}: whole"));
    }
}

#[test]
fn job_times_are_eves() {
    for (i, c) in fixture()["time"].as_array().unwrap().iter().enumerate() {
        let got = job_time_seconds(field(c, "base"), field(c, "runs"), field(c, "te"), field(c, "bonus"), activity(c["act"].as_str().unwrap()));
        same(got, field(c, "secs"), &format!("case {i}"));
    }
}

#[test]
fn install_costs_are_eves() {
    for (i, c) in fixture()["jobcost"].as_array().unwrap().iter().enumerate() {
        let o = JobOpts { structure_role_bonus_pct: opt(&c["role"]), facility_tax_pct: opt(&c["tax"]), is_alpha: c["alpha"].as_bool().unwrap() };
        same_cost(&job_cost(field(c, "eiv"), field(c, "sci"), c["act"].as_str().unwrap(), o), &c["out"], &format!("case {i}"));
    }
}

#[test]
fn the_surcharge_follows_the_activity_name() {
    for row in fixture()["surcharge"].as_array().unwrap() {
        same(scc_surcharge(row[0].as_str().unwrap()), num(&row[1]), row[0].as_str().unwrap());
    }
}

#[test]
fn quotes_are_eves() {
    for (i, c) in fixture()["quote"].as_array().unwrap().iter().enumerate() {
        let role = PriceRole::from_id(c["role"].as_str().unwrap()).unwrap();
        let side = PriceSide::from_id(c["side"].as_str().unwrap()).unwrap();
        let b = book(&c["book"]);
        same_quote(quote_unit(role, side, field(c, "qty"), opt(&c["touch"]), b.as_ref()), &c["out"], &format!("case {i}"));
    }
}

#[test]
fn rigs_reach_the_products_eve_says() {
    let ind = Industry::get();
    for row in fixture()["applies"].as_array().unwrap() {
        let (g, p) = (row[0].as_u64().unwrap() as u32, row[1].as_u64().unwrap() as u32);
        assert_eq!(ind.rig_reaches(g, p), row[2].as_bool().unwrap(), "rig group {g} on product group {p}");
    }
}

#[test]
fn facility_multipliers_are_eves() {
    let (sde, ind) = (Sde::get(), Industry::get());
    for (i, c) in fixture()["facility"].as_array().unwrap().iter().enumerate() {
        let rig = ind.rig(c["rig"].as_u64().unwrap() as u32).map(|r| (r, sde.ty(r.type_id).map(|t| t.group)));
        let (me, te) = facility_mult(
            ind,
            structure(c["struct"].as_str().unwrap()),
            rig,
            Sec::from_id(c["sec"].as_str().unwrap()).unwrap(),
            Some(c["productGroup"].as_u64().unwrap() as u32),
            activity(c["activity"].as_str().unwrap()),
        );
        same(me, field(&c["out"], "meMult"), &format!("case {i}: materials"));
        same(te, field(&c["out"], "teMult"), &format!("case {i}: time"));
    }
}

#[test]
fn the_clamp_and_the_role_guard_are_eves() {
    // structures the real list never holds: one that takes everything off, and real ones asked to do the other kind of work
    let ind = Industry::get();
    for (i, c) in fixture()["facilityEdge"].as_array().unwrap().iter().enumerate() {
        let kind = match c["kind"].as_str().unwrap() {
            "any" => StructureKind::Any,
            k => StructureKind::Only(activity(k)),
        };
        let s = Structure { id: "edge", name: "edge", material: field(c, "me"), time: field(c, "te"), tax: 0.0, set: "-", kind, cost: 0.0 };
        let (me, te) = facility_mult(ind, &s, None, Sec::from_id(c["sec"].as_str().unwrap()).unwrap(), Some(0), activity(c["activity"].as_str().unwrap()));
        same(me, field(&c["out"], "meMult"), &format!("case {i}: materials"));
        same(te, field(&c["out"], "teMult"), &format!("case {i}: time"));
    }
}

fn pricing(prices: &Value) -> Pricing {
    let mut p = Pricing::default();
    for row in prices.as_array().unwrap() {
        let t = row[0].as_u64().unwrap() as u32;
        if let Some(s) = opt(&row[1]) {
            p.sell.insert(t, s);
        }
        if let Some(b) = opt(&row[2]) {
            p.buy.insert(t, b);
        }
        if let Some(b) = book(&row[3]) {
            p.books.insert(t, b);
        }
    }
    p
}

#[test]
fn whole_jobs_are_priced_as_the_page_prices_them() {
    let f = fixture();
    let (sde, ind) = (Sde::get(), Industry::get());
    let fees = Fees { sales: field(&f["fees"], "sales"), broker: field(&f["fees"], "broker") };
    let (mut with_install, mut complete, mut incomplete, mut walked) = (0, 0, 0, 0);
    for (i, c) in f["jobs"].as_array().unwrap().iter().enumerate() {
        let (inp, out) = (&c["in"], &c["out"]);
        let spec = JobSpec {
            product: inp["product"].as_u64().unwrap() as u32,
            runs: field(inp, "runs"),
            me: field(inp, "me"),
            te: field(inp, "te"),
            structure: structure(inp["struct"].as_str().unwrap()),
            rig: Some(inp["rig"].as_u64().unwrap() as u32).filter(|r| *r != 0),
            sec: Sec::from_id(inp["sec"].as_str().unwrap()).unwrap(),
            system_cost_index: field(inp, "sci"),
            side: PriceSide::from_id(inp["side"].as_str().unwrap()).unwrap(),
        };
        let what = format!("job {i} (product {})", spec.product);
        let plan = plan(sde, ind, spec).unwrap_or_else(|| panic!("{what}: nothing builds it"));
        assert_eq!(plan.owner.blueprint.id as u64, out["bp"].as_u64().unwrap(), "{what}: blueprint");
        assert_eq!(plan.activity(), activity(out["activity"].as_str().unwrap()), "{what}: activity");
        assert_eq!(plan.owner.per_run as u64, out["qtyPerRun"].as_u64().unwrap(), "{what}: per run");
        same(plan.time_seconds, field(out, "timeSec"), &format!("{what}: time"));
        same(plan.output, field(out, "outQty"), &format!("{what}: output"));

        let adjusted: HashMap<u32, f64> = inp["adjusted"].as_array().unwrap().iter().map(|r| (r[0].as_u64().unwrap() as u32, num(&r[1]))).collect();
        let job = settle(&plan, &pricing(&inp["prices"]), &adjusted, &fees);

        let lines = out["lines"].as_array().unwrap();
        assert_eq!(job.lines.len(), lines.len(), "{what}: line count");
        for (j, (got, want)) in job.lines.iter().zip(lines).enumerate() {
            assert_eq!(got.type_id as u64, want["type"].as_u64().unwrap(), "{what}: line {j} type");
            same(got.quantity, field(want, "qty"), &format!("{what}: line {j} quantity"));
            same(got.cost, field(want, "cost"), &format!("{what}: line {j} cost"));
            // a line the book prices has `unit`, `touch` and `short`; one nothing prices has none of them
            assert_eq!(got.quote.is_some(), want.get("unit").is_some(), "{what}: line {j} priced");
            if let Some(q) = got.quote {
                same(q.unit, field(want, "unit"), &format!("{what}: line {j} unit"));
                same(q.touch, field(want, "touch"), &format!("{what}: line {j} touch"));
                same(q.short, field(want, "short"), &format!("{what}: line {j} short"));
                assert_eq!(q.walked, want["walked"].as_bool().unwrap(), "{what}: line {j} walked");
                walked += usize::from(q.walked);
            }
        }
        same_quote(job.product_quote, &out["productQuote"], &format!("{what}: product"));
        same(job.eiv, field(out, "eiv"), &format!("{what}: eiv"));
        assert_eq!(job.eiv_gap as u64, out["eivGap"].as_u64().unwrap(), "{what}: eiv gap");
        match (&job.install, out["jc"].is_null()) {
            (None, true) => {}
            (Some(g), false) => {
                same_cost(g, &out["jc"], &format!("{what}: install"));
                with_install += 1;
            }
            (g, _) => panic!("{what}: install cost {g:?}, eve says {}", out["jc"]),
        }
        same(job.material_cost, field(out, "matCost"), &format!("{what}: materials"));
        same(job.revenue, field(out, "revenue"), &format!("{what}: revenue"));
        same(job.cost, field(out, "profitCost"), &format!("{what}: cost"));
        same(job.profit, field(out, "profit"), &format!("{what}: profit"));
        assert_eq!(job.complete, out["profitOk"].as_bool().unwrap(), "{what}: complete");
        match (job.per_hour, out["perHour"].is_null()) {
            (None, true) => {}
            (Some(g), false) => same(g, field(out, "perHour"), &format!("{what}: per hour")),
            (g, _) => panic!("{what}: per hour {g:?}, eve says {}", out["perHour"]),
        }
        if job.complete {
            complete += 1;
        } else {
            incomplete += 1;
        }
    }
    // the sample must have asked every kind of question, or a green run proves little
    assert!(with_install > 100, "priced install costs: {with_install}");
    assert!(complete > 40 && incomplete > 40, "complete {complete}, incomplete {incomplete}");
    assert!(walked > 100, "walked books: {walked}");
}
