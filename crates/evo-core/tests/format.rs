//! Replays what eve's own `format.ts` printed (`tools/gen-format.mjs` runs it and writes the fixture) and demands the same text.

use evo_core::format::*;
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/format-oracle.json")).expect("the format fixture")
}

/// a number, or what stands for the ones JSON cannot carry; `null` is a missing value
fn num_of(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::Number(n) => n.as_f64(),
        Value::String(s) => Some(match s.as_str() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            "-0" => -0.0,
            other => panic!("not a number: {other}"),
        }),
        other => panic!("not a number: {other}"),
    }
}

fn text(v: &Value) -> &str {
    v.as_str().expect("text")
}

fn replay(section: &str, mut check: impl FnMut(&Value) -> Vec<(String, String)>) {
    let f = fixture();
    let rows = f[section].as_array().unwrap_or_else(|| panic!("no section {section}"));
    assert!(rows.len() >= 100, "{section}: only {} cases", rows.len());
    let mut bad = Vec::new();
    for row in rows {
        for (got, want) in check(row) {
            if got != want {
                bad.push(format!("{}: got {got:?}, eve prints {want:?}", row["n"]));
            }
        }
    }
    assert!(bad.is_empty(), "{section}: {} of {} differ, e.g.\n{}", bad.len(), rows.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn compact_isk_reads_like_the_web() {
    replay("isk", |r| {
        let n = num_of(&r["n"]);
        vec![(isk(n, 2), text(&r["d2"]).into()), (isk(n, 0), text(&r["d0"]).into()), (isk(n, 3), text(&r["d3"]).into())]
    });
}

#[test]
fn full_isk_counts_and_volumes_read_like_the_web() {
    replay("isk_full", |r| vec![(isk_full(num_of(&r["n"])), text(&r["out"]).into())]);
    replay("num", |r| vec![(num(num_of(&r["n"])), text(&r["out"]).into())]);
    replay("vol", |r| vec![(vol(num_of(&r["n"])), text(&r["out"]).into())]);
    replay("units", |r| vec![(units(num_of(&r["n"])), text(&r["out"]).into())]);
}

#[test]
fn percentages_rates_and_spans_read_like_the_web() {
    replay("pct", |r| vec![(pct(num_of(&r["n"]), r["digits"].as_u64().expect("digits") as usize), text(&r["out"]).into())]);
    replay("pct_default", |r| vec![(pct(num_of(&r["n"]), 1), text(&r["out"]).into())]);
    replay("rate", |r| vec![(rate(num_of(&r["n"])), text(&r["out"]).into())]);
    replay("dur_long", |r| vec![(dur_long(num_of(&r["s"]).expect("seconds")), text(&r["out"]).into())]);
}
