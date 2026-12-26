//! The parsers against eve's own `intel.ts`, run on thousands of pastes by `tools/gen-intel.mjs`.

use evo_intel::{DscanRow, SigRow, parse_dscan, parse_local, parse_sigs, sniff_paste};
use serde_json::Value;

fn oracle() -> Value {
    serde_json::from_str(include_str!("fixtures/intel-oracle.json")).unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}

#[test]
fn a_local_paste_makes_the_pilots_eve_makes() {
    let o = oracle();
    let cases = o["cases"].as_array().unwrap();
    assert!(cases.len() > 6000, "{} cases", cases.len());
    for c in cases {
        let text = c["text"].as_str().unwrap();
        assert_eq!(parse_local(text), strings(&c["local"]), "{text:?}");
    }
}

#[test]
fn a_scan_paste_makes_the_rows_eve_makes() {
    let o = oracle();
    let mut rows = 0;
    for c in o["cases"].as_array().unwrap() {
        let text = c["text"].as_str().unwrap();
        let want: Vec<DscanRow> = c["dscan"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| DscanRow {
                name: r["name"].as_str().unwrap().into(),
                type_name: r["typeName"].as_str().unwrap().into(),
                distance: r["distance"].as_str().unwrap().into(),
            })
            .collect();
        rows += want.len();
        assert_eq!(parse_dscan(text), want, "{text:?}");
    }
    assert!(rows > 5000, "{rows} rows");
}

#[test]
fn a_probe_paste_makes_the_signatures_eve_makes() {
    let o = oracle();
    let mut sigs = 0;
    for c in o["cases"].as_array().unwrap() {
        let text = c["text"].as_str().unwrap();
        let want: Vec<SigRow> = c["sigs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| SigRow {
                code: r["code"].as_str().unwrap().into(),
                name: r["name"].as_str().unwrap().into(),
                kind: r["type"].as_str().unwrap().into(),
                strength: r["strength"].as_str().unwrap().into(),
            })
            .collect();
        sigs += want.len();
        assert_eq!(parse_sigs(text), want, "{text:?}");
    }
    assert!(sigs > 400, "{sigs} signatures");
}

#[test]
fn a_paste_is_taken_for_what_eve_takes_it_for() {
    let o = oracle();
    let mut kinds = std::collections::HashMap::new();
    for c in o["cases"].as_array().unwrap() {
        let text = c["text"].as_str().unwrap();
        let want = c["sniff"].as_str().unwrap();
        assert_eq!(sniff_paste(text).id(), want, "{text:?}");
        *kinds.entry(want).or_insert(0) += 1;
    }
    for k in ["local", "dscan", "sigs", "unknown"] {
        assert!(kinds.get(k).copied().unwrap_or(0) > 20, "{k}: {kinds:?}");
    }
}
