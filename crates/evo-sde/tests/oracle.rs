//! The baked data and its search against what eve's own files and `type-search.ts` say (`tools/gen-sde.mjs` writes the fixture).

use evo_sde::map::{Map, Place};
use evo_sde::{Sde, hubs};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/sde-oracle.json")).expect("the fixture is JSON")
}

#[test]
fn the_counts_are_eves() {
    let f = fixture();
    let c = &f["counts"];
    let n = |k: &str| c[k].as_u64().unwrap() as usize;
    assert_eq!(Sde::get().counts(), [n("types"), n("groups"), n("regions"), n("systems"), n("stations")]);
    assert_eq!(Sde::get().constellation_count(), n("constellations"));
    assert_eq!(Sde::get().build, f["build"].as_u64().unwrap().to_string(), "the build the text says it was made from");
}

#[test]
fn every_sampled_record_is_what_eves_file_has() {
    let f = fixture();
    let sde = Sde::get();
    let r = &f["records"];
    for t in r["types"].as_array().unwrap() {
        let id = t["i"].as_u64().unwrap() as u32;
        let got = sde.ty(id).unwrap_or_else(|| panic!("type {id} is missing"));
        assert_eq!(got.name, t["n"].as_str().unwrap(), "type {id}");
        assert_eq!(u64::from(got.group), t["g"].as_u64().unwrap(), "type {id} group");
        assert_eq!(u64::from(got.market_group), t["m"].as_u64().unwrap(), "type {id} market group");
        assert_eq!(got.volume, t["v"].as_f64(), "type {id} volume");
    }
    for g in r["groups"].as_array().unwrap() {
        let got = sde.market_group(g["i"].as_u64().unwrap() as u32).unwrap();
        assert_eq!((got.name, u64::from(got.parent)), (g["n"].as_str().unwrap(), g["p"].as_u64().unwrap()));
    }
    let regions = r["regions"].as_array().unwrap();
    assert_eq!(sde.regions().len(), regions.len());
    for x in regions {
        assert_eq!(sde.region(x["i"].as_u64().unwrap() as u32).unwrap().name, x["n"].as_str().unwrap());
    }
    let constellations = r["constellations"].as_array().unwrap();
    assert_eq!(sde.constellation_count(), constellations.len());
    for c in constellations {
        let got = sde.constellation(c["i"].as_u64().unwrap() as u32).unwrap();
        assert_eq!((got.name, u64::from(got.region)), (c["n"].as_str().unwrap(), c["r"].as_u64().unwrap()));
    }
    for s in r["systems"].as_array().unwrap() {
        let got = sde.system(s["i"].as_u64().unwrap() as u32).unwrap();
        assert_eq!(
            (got.name, u64::from(got.region), u64::from(got.constellation), got.security),
            (s["n"].as_str().unwrap(), s["r"].as_u64().unwrap(), s["c"].as_u64().unwrap(), s["s"].as_f64())
        );
        let home = sde.constellation(got.constellation).expect("a system's constellation exists");
        assert_eq!(home.region, got.region, "a system and its constellation share a region");
    }
    for s in r["stations"].as_array().unwrap() {
        let got = sde.station(s["i"].as_u64().unwrap() as u32).unwrap();
        assert_eq!((got.name, u64::from(got.system), u64::from(got.region)), (s["n"].as_str().unwrap(), s["s"].as_u64().unwrap(), s["r"].as_u64().unwrap()));
    }
}

#[test]
fn the_search_answers_what_eves_type_search_answers() {
    let f = fixture();
    let sde = Sde::get();
    let cases = f["search"].as_array().unwrap();
    assert!(cases.len() > 300);
    for c in cases {
        let q = c["q"].as_str().unwrap();
        let ids = |v: &Value| v.as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u32).collect::<Vec<_>>();
        let got: Vec<u32> = sde.search(q, 24).iter().map(|t| t.id).collect();
        assert_eq!(got, ids(&c["ids"]), "search {q:?}");
        let top: Vec<u32> = sde.search(q, 1).iter().map(|t| t.id).collect();
        assert_eq!(top, ids(&c["top"]), "top of {q:?}");
        assert_eq!(sde.resolve(q).map(|t| t.id), c["resolved"].as_u64().map(|x| x as u32), "resolve {q:?}");
    }
}

#[test]
fn the_hubs_and_the_places_of_books_are_eves() {
    let sde = Sde::get();
    for h in hubs::HUBS {
        assert_eq!(sde.region(h.region_id).unwrap().name, h.region);
        let st = sde.station(h.station_id as u32).unwrap_or_else(|| panic!("{}", h.hub));
        assert!(st.name.starts_with(h.hub), "{}: {}", h.hub, st.name);
        assert_eq!(st.region, h.region_id, "the hub station is in the hub region");
    }
    assert_eq!(hubs::book_scope(34, 10000002), hubs::Scope { region_id: 10000002, station_id: Some(60003760) });
    assert_eq!(hubs::book_scope(34, 10000001), hubs::Scope { region_id: 10000001, station_id: None });
    assert_eq!(hubs::book_scope(44992, 10000002), hubs::Scope { region_id: 19000001, station_id: None });
    assert_eq!(sde.ty(hubs::PLEX_TYPE_ID).unwrap().name, "PLEX");
    assert_eq!(hubs::hub_named(" jita ").unwrap().hub, "Jita");
    assert_eq!(hubs::hub_named("the forge").unwrap().hub, "Jita");
    assert!(hubs::hub_named("nowhere").is_none());
}

#[test]
fn a_system_knows_its_constellation_and_that_its_region() {
    let sde = Sde::get();
    let jita = sde.system(30000142).unwrap();
    assert_eq!(jita.name, "Jita");
    let con = sde.constellation(jita.constellation).unwrap();
    assert_eq!(con.name, "Kimotoro");
    assert_eq!(sde.region(con.region).unwrap().name, "The Forge");
    assert!(sde.constellation(0).is_none());
}

#[test]
fn the_market_tree_walks_up_to_a_root() {
    let sde = Sde::get();
    let trit = sde.ty(34).unwrap();
    assert_eq!(trit.name, "Tritanium");
    let path = sde.group_path(trit.market_group);
    assert!(path.len() >= 2, "{path:?}");
    assert_eq!(*path.last().unwrap(), sde.market_group(trit.market_group).unwrap().name);
    assert!(sde.group_path(0).is_empty() && sde.group_path(u32::MAX).is_empty());
}

#[test]
fn a_damaged_file_is_refused_with_the_line() {
    for (text, want) in [
        ("#types\tid\n\t1\tName\tx\t0\t\n", "line 2: group is not a number"),
        ("#types\tid\n\t1\tName\t1\t0\n", "line 2: 4 fields, wanted 5"),
        ("#systems\tid\n\t1\tName\t1\t0.5\n", "line 2: 4 fields, wanted 5"),
        ("#constellations\tid\n\t1\tName\n", "line 2: 2 fields, wanted 3"),
        ("\t1\tName\t1\t0\t\n", "line 1: a row before any section"),
        ("#unknown\n", "line 1: a section called"),
        ("#types\tid\nno tab here\n", "line 2: a row that does not start with a tab"),
        ("", "no types or no regions"),
    ] {
        let err = Sde::parse(Box::leak(text.to_string().into_boxed_str())).err().unwrap_or_else(|| panic!("{text:?} was accepted"));
        assert!(err.0.starts_with(want), "{text:?}: {err}");
    }
}

#[test]
fn it_parses_fast_enough_to_do_at_start() {
    let t = std::time::Instant::now();
    let n = Sde::get().types().len();
    let took = t.elapsed();
    assert!(n > 20_000);
    // generous: a debug build on a busy machine; the release build takes a few milliseconds
    assert!(took < std::time::Duration::from_secs(3), "{took:?}");
}

#[test]
fn the_map_is_eves() {
    let f = fixture();
    let map = Map::get();
    let c = &f["counts"];
    assert_eq!(map.places().len(), c["systems"].as_u64().unwrap() as usize, "a place for every system");
    assert_eq!(map.jumps().len(), c["jumps"].as_u64().unwrap() as usize);
    let at: std::collections::HashMap<u32, &Place> = map.places().iter().map(|p| (p.id, p)).collect();
    assert_eq!(at.len(), map.places().len(), "a system is placed once");
    for p in f["records"]["points"].as_array().unwrap() {
        let got = at[&(p["i"].as_u64().unwrap() as u32)];
        assert_eq!((got.x, got.y, got.z), (p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap(), p["z"].as_f64().unwrap()));
    }
    // in the order of eve's own list: the first of the sample and the stride are the same rows
    let jumps = f["records"]["jumps"].as_array().unwrap();
    for (k, j) in jumps.iter().enumerate() {
        let want = (j[0].as_u64().unwrap() as u32, j[1].as_u64().unwrap() as u32);
        assert_eq!(map.jumps()[k * map.jumps().len() / jumps.len()], want, "gate pair {k}");
    }
    // every system the map places is one the game data names, and the other way round
    let sde = Sde::get();
    assert!(map.places().iter().all(|p| sde.system(p.id).is_some()));
    assert!(map.jumps().iter().all(|(a, b)| at.contains_key(a) && at.contains_key(b)), "a gate joins two placed systems");
}

#[test]
fn a_damaged_map_is_refused_with_the_line() {
    for (text, want) in [
        ("#systems\tid\n\t1\t0\t0\n", "line 2: 3 fields, wanted 4"),
        ("#systems\tid\n\t1\t0\tx\t0\n", "line 2: y is not a number"),
        ("#jumps\tfrom\n\t1\n", "line 2: 1 fields, wanted 2"),
        ("#jumps\tfrom\n\t1\t-2\n", "line 2: system id is not a number"),
        ("\t1\t2\n", "line 1: a row before any section"),
        ("#stars\n", "line 1: a section called"),
        ("#jumps\tfrom\nno tab here\n", "line 2: a row that does not start with a tab"),
        ("#systems\tid\n\t1\t0\t0\t0\n", "no systems or no stargates"),
        ("", "no systems or no stargates"),
    ] {
        let err = Map::parse(text).err().unwrap_or_else(|| panic!("{text:?} was accepted"));
        assert!(err.0.starts_with(want), "{text:?}: {err}");
    }
    let two = Map::parse("# evevoid map v1. x\n#systems\tid\tx\ty\tz\n\t7\t1.5\t-2\t0\n\n#jumps\tfrom\tto\n\t7\t8\n").expect("a small map parses");
    assert_eq!((two.places(), two.jumps()), (&[Place { id: 7, x: 1.5, y: -2.0, z: 0.0 }][..], &[(7, 8)][..]));
}
