//! The wave against what eve's own `wave.ts` draws (`tools/gen-wave.mjs` writes the fixture).

use evo_core::wave::wave;

#[test]
fn the_wave_is_the_wave_eve_draws() {
    let f: serde_json::Value = serde_json::from_str(include_str!("fixtures/wave-oracle.json")).expect("the fixture is JSON");
    let cases = f["cases"].as_array().unwrap();
    assert!(cases.len() > 300, "the fixture has its cases");
    for c in cases {
        let (seed, n, out) = (c["seed"].as_str().unwrap(), c["n"].as_u64().unwrap() as usize, c["out"].as_str().unwrap());
        assert_eq!(wave(seed, n), out, "wave({seed:?}, {n})");
    }
}

#[test]
fn a_wave_is_continuous_and_has_the_length_asked_for() {
    for seed in ["MKT", "", "ü"] {
        let w: Vec<char> = wave(seed, 40).chars().collect();
        assert_eq!(w.len(), 40);
        // a rise starts low and a fall starts high: a high flat never follows a low flat directly
        let mut high = None;
        for &g in &w {
            let (from, to) = match g {
                '_' => (false, false),
                '‾' => (true, true),
                '/' => (false, true),
                '\\' => (true, false),
                other => panic!("{other:?} is no wave glyph"),
            };
            if let Some(h) = high {
                assert_eq!(h, from, "{seed:?}: {w:?}");
            }
            high = Some(to);
        }
    }
}
