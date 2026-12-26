//! The front line and the scoreboard against eve's own `fwBoard`, run on 130 boards by `tools/gen-war.mjs`. The raw rows go through the
//! ESI parser and then the board maths, so both are under the oracle.

use evo_esi::{parse_fw_stats, parse_fw_systems};
use evo_war::{Place, front_line, scoreboard};
use serde_json::Value;

fn oracle() -> Value {
    serde_json::from_str(include_str!("fixtures/war-oracle.json")).unwrap()
}

/// the game's own data stands in for eve's universe: the names and security of the systems eve looked up
fn place(id: u32) -> Option<Place> {
    let s = evo_sde::Sde::get().system(id)?;
    Some(Place { name: s.name.to_string(), security: s.security })
}

#[test]
fn the_front_line_is_the_one_eve_draws() {
    let o = oracle();
    let cases = o["cases"].as_array().unwrap();
    assert!(cases.len() >= 130, "{} boards", cases.len());
    let mut rows = 0;
    for (n, c) in cases.iter().enumerate() {
        let systems = parse_fw_systems(&c["systems"].to_string()).unwrap();
        let got = front_line(&systems, place);
        let want = c["front"].as_array().unwrap();
        assert_eq!(got.len(), want.len(), "board {n}: how many rows");
        for (g, w) in got.iter().zip(want) {
            assert_eq!(u64::from(g.id), w["id"].as_u64().unwrap(), "board {n}: the order");
            assert_eq!(g.name, w["name"].as_str().unwrap(), "board {n}");
            assert_eq!(g.security, w["sec"].as_f64(), "board {n}: security of {}", g.name);
            assert_eq!(u64::from(g.contest), w["contest"].as_u64().unwrap(), "board {n}: the percent of {}", g.name);
            assert_eq!(g.state, w["state"].as_str().unwrap(), "board {n}");
            assert_eq!(g.owner.map(u64::from), w["owner"].as_u64(), "board {n}: owner of {}", g.name);
            assert_eq!(g.occupier.map(u64::from), w["occupier"].as_u64(), "board {n}: occupier of {}", g.name);
        }
        rows += got.len();
    }
    assert!(rows > 800, "{rows} front-line rows were compared");
}

#[test]
fn the_scoreboard_is_the_one_eve_draws() {
    let o = oracle();
    let mut rows = 0;
    for (n, c) in o["cases"].as_array().unwrap().iter().enumerate() {
        let stats = parse_fw_stats(&c["stats"].to_string()).unwrap();
        let got = scoreboard(&stats);
        let want = c["board"].as_array().unwrap();
        assert_eq!(got.len(), want.len(), "board {n}: how many rows");
        for (g, w) in got.iter().zip(want) {
            assert_eq!(u64::from(g.id), w["id"].as_u64().unwrap(), "board {n}: the order");
            assert_eq!(g.pilots, w["pilots"].as_f64().unwrap(), "board {n}: pilots of {}", g.id);
            assert_eq!(g.kills_last_week, w["kills"].as_f64().unwrap(), "board {n}: kills of {}", g.id);
            assert_eq!(g.victory_points_last_week, w["vp"].as_f64().unwrap(), "board {n}: points of {}", g.id);
            assert_eq!(g.systems_controlled, w["held"].as_f64().unwrap(), "board {n}: systems of {}", g.id);
        }
        rows += got.len();
    }
    assert!(rows > 100, "{rows} scoreboard rows were compared");
}

#[test]
fn a_security_is_shown_banded_and_coloured_as_eve_shows_it() {
    let o = oracle();
    let secs = o["sec"].as_array().unwrap();
    assert!(secs.len() > 2000, "{} values", secs.len());
    for w in secs {
        let v = w["v"].as_f64().unwrap();
        assert_eq!(evo_war::sec_disp(v), w["disp"].as_f64().unwrap(), "shown value of {v}");
        assert_eq!(evo_war::sec_str(v), w["str"].as_str().unwrap(), "printed value of {v}");
        assert_eq!(evo_war::sec_band(v).short(), w["band"].as_str().unwrap(), "band of {v}");
        assert_eq!(format!("#{:06x}", evo_war::sec_color(v)), w["color"].as_str().unwrap(), "colour of {v}");
    }
}

#[test]
fn the_factions_are_eves_with_their_names_and_colours() {
    // eve names a colour by a style variable: its categorical set (styles/viz.css) and the war room's coral (styles/base.css)
    let var = |v: &str| match v {
        "var(--c1)" => 0x4cc46e,
        "var(--c2)" => 0xb270df,
        "var(--c3)" => 0xf8c20d,
        "var(--c4)" => 0x41e8ca,
        "var(--c5)" => 0xe06d00,
        "var(--c6)" => 0xfc90bc,
        "var(--flare)" => 0xff7b54,
        other => panic!("a colour this test does not know: {other}"),
    };
    let o = oracle();
    let want = o["facs"].as_array().unwrap();
    assert_eq!(want.len(), evo_war::FACS.len());
    for (w, f) in want.iter().zip(evo_war::FACS) {
        assert_eq!(u64::from(f.id), w["id"].as_u64().unwrap());
        assert_eq!(f.name, w["name"].as_str().unwrap());
        assert_eq!(f.short, w["short"].as_str().unwrap());
        assert_eq!(f.color, var(w["color"].as_str().unwrap()), "colour of {}", f.name);
    }
}
