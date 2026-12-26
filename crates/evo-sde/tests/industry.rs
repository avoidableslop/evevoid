//! The industry data against what eve's own files and `rigs.ts` say (`tools/gen-industry.mjs` writes the fixture).

use evo_sde::industry::{Activity, Industry};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/industry-oracle.json")).expect("the fixture is JSON")
}

fn act(s: &str) -> Activity {
    match s {
        "manufacturing" => Activity::Manufacturing,
        "reaction" => Activity::Reaction,
        other => panic!("an activity called {other}"),
    }
}

#[test]
fn the_counts_are_eves() {
    let f = fixture();
    let c = &f["counts"];
    let d = Industry::get();
    assert_eq!(d.blueprints().len() as u64, c["blueprints"].as_u64().unwrap());
    assert_eq!(d.rigs().len() as u64, c["rigs"].as_u64().unwrap());
    assert_eq!(d.rig_groups().len() as u64, c["rigGroups"].as_u64().unwrap());
    let products = f["products"].as_array().unwrap();
    assert_eq!(products.len() as u64, c["products"].as_u64().unwrap());
}

#[test]
fn every_product_belongs_to_the_blueprint_eve_gives_it() {
    let f = fixture();
    let d = Industry::get();
    for row in f["products"].as_array().unwrap() {
        let (product, bp, a, per) =
            (row[0].as_u64().unwrap() as u32, row[1].as_u64().unwrap() as u32, row[2].as_str().unwrap(), row[3].as_u64().unwrap() as u32);
        let o = d.owner_of(product).unwrap_or_else(|| panic!("product {product} has no blueprint"));
        assert_eq!((o.blueprint.id, o.activity, o.per_run), (bp, act(a), per.max(1)), "product {product}");
    }
    assert!(d.owner_of(1).is_none(), "an item nothing builds");
}

#[test]
fn a_sample_of_blueprints_reads_back_as_eve_has_them() {
    let f = fixture();
    let d = Industry::get();
    for b in f["blueprints"].as_array().unwrap() {
        let id = b["bp"].as_u64().unwrap() as u32;
        let got = d.blueprint(id).unwrap_or_else(|| panic!("blueprint {id} is missing"));
        assert_eq!(
            (u64::from(got.max_runs), u64::from(got.manufacturing_seconds), u64::from(got.reaction_seconds)),
            (b["mpl"].as_u64().unwrap(), b["mt"].as_u64().unwrap(), b["rt"].as_u64().unwrap()),
            "blueprint {id}"
        );
        for a in [Activity::Manufacturing, Activity::Reaction] {
            let want: Vec<(u32, u32)> = b["mats"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|m| m[0] == a.id())
                .map(|m| (m[1].as_u64().unwrap() as u32, m[2].as_u64().unwrap() as u32))
                .collect();
            let have: Vec<(u32, u32)> = got.materials(a).map(|l| (l.type_id, l.quantity)).collect();
            assert_eq!(have, want, "blueprint {id} {}: materials, in order", a.id());
            let want = b["prods"].as_array().unwrap().iter().find(|m| m[0] == a.id()).map(|m| (m[1].as_u64().unwrap() as u32, m[2].as_u64().unwrap() as u32));
            assert_eq!(got.product(a).map(|l| (l.type_id, l.quantity)), want, "blueprint {id} {}: product", a.id());
        }
    }
}

#[test]
fn the_rigs_and_what_each_kind_reaches_are_eves() {
    let f = fixture();
    let d = Industry::get();
    for r in f["rigs"].as_array().unwrap() {
        let got = d.rig(r["type_id"].as_u64().unwrap() as u32).expect("a rig");
        assert_eq!(
            (got.name, got.set, got.category, got.material_bonus, got.time_bonus),
            (
                r["name"].as_str().unwrap(),
                r["set_size"].as_str().unwrap(),
                r["category"].as_str().unwrap(),
                r["me_bonus"].as_f64().unwrap(),
                r["te_bonus"].as_f64().unwrap()
            )
        );
    }
    let want: Vec<(u32, Vec<u32>)> = f["rigGroups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| (g[0].as_u64().unwrap() as u32, g[1].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u32).collect()))
        .collect();
    let mut want = want;
    want.sort_unstable();
    assert_eq!(d.rig_groups(), want);
}

#[test]
fn a_reaction_with_no_time_of_its_own_runs_at_the_manufacturing_time() {
    // `isRxn ? bp.rt || bp.mt : bp.mt`: the fallback is eve's, and a zero is what triggers it
    let d = Industry::get();
    let mut seen_own = false;
    for b in d.blueprints() {
        if b.product(Activity::Reaction).is_some() {
            let want = if b.reaction_seconds != 0 { b.reaction_seconds } else { b.manufacturing_seconds };
            assert_eq!(b.base_seconds(Activity::Reaction), want);
            seen_own |= b.reaction_seconds != 0;
        }
        assert_eq!(b.base_seconds(Activity::Manufacturing), b.manufacturing_seconds);
    }
    assert!(seen_own, "some reaction has its own time");
}
