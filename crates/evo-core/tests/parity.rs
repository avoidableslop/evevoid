//! The command grammar against the web app: `tests/fixtures/modules-oracle.json` holds what eve's own `resolveCommand`, `searchModules`
//! and `moduleAt` answered for every code, alias and prefix of them, in both cases, with and without arguments (`node tools/gen-modules.mjs`).

use evo_core::{MODULES, module_at, resolve_command, search_modules};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/modules-oracle.json")).expect("the fixture is JSON")
}

#[test]
fn the_table_is_the_one_the_fixture_was_made_from() {
    assert_eq!(fixture()["modules"].as_u64(), Some(MODULES.len() as u64), "regenerate with tools/gen-modules.mjs");
}

#[test]
fn every_command_resolves_to_the_module_and_argument_eve_resolves_it_to() {
    let f = fixture();
    let rows = f["resolve"].as_array().unwrap();
    assert!(rows.len() > 1000);
    for row in rows {
        let q = row["q"].as_str().unwrap();
        let got = resolve_command(q).map(|(m, a)| (m.code.to_string(), a));
        let want = row["code"].as_str().map(|c| (c.to_string(), row["arg"].as_str().unwrap().to_string()));
        assert_eq!(got, want, "resolve({q:?})");
    }
}

#[test]
fn every_search_ranks_the_modules_in_eves_order() {
    let f = fixture();
    for row in f["search"].as_array().unwrap() {
        let q = row["q"].as_str().unwrap();
        let got: Vec<&str> = search_modules(q).iter().map(|m| m.code).collect();
        let want: Vec<&str> = row["codes"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
        assert_eq!(got, want, "search({q:?})");
    }
}

#[test]
fn every_path_belongs_to_the_module_eve_says() {
    let f = fixture();
    for row in f["at"].as_array().unwrap() {
        let p = row["path"].as_str().unwrap();
        let got = module_at(p).map(|m| m.code);
        assert_eq!(got, row["code"].as_str(), "moduleAt({p:?})");
    }
}
