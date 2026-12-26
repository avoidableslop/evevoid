//! Every theme, in every style, dark and light, against the original. `tests/fixtures/theme-oracle.json` is made by compiling xcywm-px's own
//! `theme.rs` and `style.rs` unchanged (`cargo xtask oracle`), so a difference here is a difference from what xcysh draws.

use evo_theme::{C, Kind, PRESETS, Palette, Theme};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/theme-oracle.json")).expect("the fixture is JSON")
}
fn hex8(v: &Value) -> u32 {
    u32::from_str_radix(v.as_str().expect("a colour string"), 16).expect("hex")
}
fn kind(id: &str) -> Kind {
    Kind::from_id(id).unwrap_or_else(|| panic!("style {id}"))
}

#[test]
fn the_fifteen_palettes_are_the_originals() {
    let f = fixture();
    let rows = f["presets"].as_array().unwrap();
    assert_eq!(rows.len(), 15);
    assert_eq!(PRESETS.len(), 15);
    for (row, p) in rows.iter().zip(PRESETS) {
        assert_eq!(row["id"], p.id);
        assert_eq!(row["name"], p.name);
        let pal: Vec<u32> = row["pal"].as_array().unwrap().iter().map(|c| u32::from_str_radix(c.as_str().unwrap(), 16).unwrap()).collect();
        assert_eq!(pal, [p.pal.bg, p.pal.ink, p.pal.accent, p.pal.second, p.pal.alert], "{}", p.id);
    }
}

#[test]
fn an_accent_of_your_own_derives_the_other_four_colours_as_the_original_does() {
    for row in fixture()["derived"].as_array().unwrap() {
        let a = u32::from_str_radix(row["accent"].as_str().unwrap(), 16).unwrap();
        let p = Palette::from(a);
        let h = |k: &str| u32::from_str_radix(row[k].as_str().unwrap(), 16).unwrap();
        assert_eq!([p.bg, p.ink, p.second, p.alert], [h("bg"), h("ink"), h("second"), h("alert")], "{a:06x}");
    }
}

fn same(case: &Value, got: &Theme) {
    let want = &case["theme"];
    let who = format!("{} {} {} light={}", case["case"], case.get("id").or(case.get("accent")).unwrap_or(&Value::Null), case["style"], case["light"]);
    for (name, c) in [
        ("bg", got.bg),
        ("panel", got.panel),
        ("surface", got.surface),
        ("surface_hi", got.surface_hi),
        ("code_bg", got.code_bg),
        ("border", got.border),
        ("dim", got.dim),
        ("red", got.red),
        ("two", got.two),
        ("blood", got.blood),
        ("glow", got.glow),
        ("ember", got.ember),
        ("selection", got.selection),
        ("text", got.text),
        ("text_dim", got.text_dim),
        ("text_faint", got.text_faint),
        ("on_accent", got.on_accent),
        ("text_hi", got.text_hi),
        ("shade", got.shade),
        ("ok", got.ok),
        ("warn", got.warn),
        ("err", got.err),
    ] {
        assert_eq!(c, C(hex8(&want[name])), "{who}: {name} is {:08x}, the original draws {}", c.0, want[name]);
    }
    assert_eq!(got.light, want["light"].as_bool().unwrap(), "{who}");
    assert!((got.plate_floor as f64 - want["plate_floor"].as_f64().unwrap()).abs() < 1e-6, "{who}: plate floor");
    assert!((got.glass as f64 - want["glass"].as_f64().unwrap()).abs() < 1e-6, "{who}: glass");
}

fn f(case: &Value, k: &str) -> f32 {
    case[k].as_f64().unwrap() as f32
}

#[test]
fn every_theme_in_every_style_dark_and_light_is_the_colour_xcysh_draws() {
    let f_ = fixture();
    let mut n = 0;
    for case in f_["themes"].as_array().unwrap() {
        let light = case["light"].as_bool().unwrap();
        let base = |pal: Palette, guarded: bool| {
            let make = if guarded { Theme::new } else { Theme::new_unguarded };
            make(pal, f(case, "tint"), f(case, "glass"), f(case, "lift"), f(case, "inner"), light)
        };
        let pal = |case: &Value| match case.get("id").and_then(Value::as_str) {
            Some(id) => PRESETS.iter().find(|p| p.id == id).expect("a known preset").pal,
            None => Palette::from(u32::from_str_radix(case["accent"].as_str().unwrap(), 16).unwrap()),
        };
        let t = match case["case"].as_str().unwrap() {
            "preset" | "sliders" | "accent" => base(pal(case), true).dressed(kind(case["style"].as_str().unwrap())),
            "unguarded" => base(pal(case), false).dressed(kind(case["style"].as_str().unwrap())),
            "high_contrast" => base(pal(case), true).dressed(kind(case["style"].as_str().unwrap())).high_contrast(),
            other => panic!("a case this test does not know: {other}"),
        };
        same(case, &t);
        n += 1;
    }
    assert_eq!(n, 174, "15 themes × 2 sides × 3 styles, the sliders, own accents and high contrast");
}

#[test]
fn every_theme_is_usable_in_every_style_and_the_styles_only_change_how_loud_the_lines_are() {
    for p in PRESETS {
        for light in [false, true] {
            let t = Theme::new(p.pal, 1.0, 1.0, 0.0, 1.0, light);
            let [px, term, modern] = [Kind::Pixel, Kind::Terminal, Kind::Modern].map(|k| t.dressed(k));
            for d in [px, term, modern] {
                assert_eq!((d.bg, d.panel, d.text, d.red), (t.bg, t.panel, t.text, t.red), "{}: the colours are the theme's", p.id);
            }
            assert_ne!(px.border, term.border, "{}: the pixel and the terminal outline differently", p.id);
        }
    }
}
