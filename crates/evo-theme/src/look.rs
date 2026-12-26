//! A look is what a person has chosen: one of three styles, one of fifteen themes (or an accent of their own), dark or light, and a few
//! sliders. It is written in the dialect of oxcyde's `~/.config/xcywm/style.json`, so evevoid reads that file as it is, and keeps its own
//! choices in the same words. The merge and the defaults follow `look.rs` of xcywm-px.

use crate::color::C;
use crate::style::{Corners, Kind, Shadow, Style};
use crate::theme::{Palette, Preset, Theme, parse_hex};
use serde_json::{Map, Value};

/// what is chosen, as the person's settings page edits it; every field is one key of the file
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub kind: Kind,
    pub corners: Option<Corners>,
    pub radius: Option<u8>,
    pub shadow: Option<Shadow>,
    pub bevel: Option<bool>,
    pub cells: Option<bool>,
    pub smooth: Option<bool>,
    /// a theme id: `noir` … `abyss`; an unknown one is `noir`
    pub palette: String,
    /// an accent of the person's own (`#rrggbb`), which every tone is derived from instead of the theme's five colours
    pub accent: Option<u32>,
    /// absent: dark
    pub light: Option<bool>,
    /// how strongly the graphite takes the accent's hue, 0..1
    pub tint: f32,
    /// panel brightness: 0 near-black graphite, 1 noticeably lighter
    pub lift: f32,
    /// opacity of cards and fields inside panels, 0.2..1
    pub inner: f32,
    pub readability_guard: bool,
    pub high_contrast: bool,
    pub colors: Map<String, Value>,
    pub animations: bool,
    pub anim_speed: f32,
    pub reduce_motion: bool,
    pub lite: bool,
    /// "" follows the system
    pub lang: String,
    /// "" is the style's own font
    pub font: String,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            kind: Kind::Modern,
            corners: None,
            radius: None,
            shadow: None,
            bevel: None,
            cells: None,
            smooth: None,
            palette: "noir".into(),
            accent: None,
            light: None,
            tint: 1.0,
            lift: 0.0,
            inner: 1.0,
            readability_guard: true,
            high_contrast: false,
            colors: Map::new(),
            animations: true,
            anim_speed: 1.0,
            reduce_motion: false,
            lite: false,
            lang: String::new(),
            font: String::new(),
        }
    }
}

fn f32_of(v: &Value, k: &str, d: f32) -> f32 {
    v.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(d)
}
fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
fn bool_of(v: &Value, k: &str, d: bool) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(d)
}

impl Settings {
    /// lenient: a key that is missing or of the wrong kind takes its default, an unknown key is skipped
    pub fn from_value(v: &Value) -> Settings {
        let d = Settings::default();
        let font = if str_of(v, "font").is_empty() { str_of(v, "fontShell") } else { str_of(v, "font") };
        Settings {
            kind: Style::of(str_of(v, "preset")).kind,
            corners: Corners::from_id(str_of(v, "corners")),
            radius: v.get("radius").and_then(Value::as_i64).map(|x| x.clamp(0, 64) as u8),
            shadow: Shadow::from_id(str_of(v, "shadow")),
            bevel: v.get("bevel").and_then(Value::as_bool),
            cells: v.get("cells").and_then(Value::as_bool),
            smooth: v.get("smooth").and_then(Value::as_bool),
            palette: Preset::of(str_of(v, "palette")).id.to_string(),
            accent: parse_hex(str_of(v, "accent")),
            light: v.get("light").and_then(Value::as_bool),
            tint: f32_of(v, "tint", d.tint).clamp(0.0, 1.0),
            lift: f32_of(v, "lift", d.lift).clamp(0.0, 1.0),
            inner: f32_of(v, "inner", d.inner).clamp(0.2, 1.0),
            readability_guard: bool_of(v, "readabilityGuard", true),
            high_contrast: bool_of(v, "highContrast", false),
            colors: v.get("colors").and_then(Value::as_object).cloned().unwrap_or_default(),
            animations: bool_of(v, "animations", true),
            anim_speed: f32_of(v, "animSpeed", 1.0).clamp(0.1, 10.0),
            reduce_motion: bool_of(v, "reduceMotion", false),
            lite: bool_of(v, "lite", false),
            lang: str_of(v, "lang").to_string(),
            font: font.to_string(),
        }
    }

    /// the same keys; every choice is written, so the file reads as a record of what was picked
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("preset".into(), self.kind.id().into());
        m.insert("palette".into(), self.palette.clone().into());
        m.insert("accent".into(), self.accent.map(|a| format!("#{a:06x}")).unwrap_or_default().into());
        if let Some(l) = self.light {
            m.insert("light".into(), l.into());
        }
        let num = |x: f32| Value::from((x as f64 * 1000.0).round() / 1000.0);
        m.insert("tint".into(), num(self.tint));
        m.insert("lift".into(), num(self.lift));
        m.insert("inner".into(), num(self.inner));
        m.insert("readabilityGuard".into(), self.readability_guard.into());
        m.insert("highContrast".into(), self.high_contrast.into());
        if let Some(c) = self.corners {
            m.insert(
                "corners".into(),
                match c {
                    Corners::Notch => "notch",
                    Corners::Round => "round",
                    Corners::Square => "square",
                }
                .into(),
            );
        }
        if let Some(s) = self.shadow {
            m.insert(
                "shadow".into(),
                match s {
                    Shadow::Hard => "hard",
                    Shadow::Soft => "soft",
                    Shadow::Off => "none",
                }
                .into(),
            );
        }
        if let Some(r) = self.radius {
            m.insert("radius".into(), r.into());
        }
        for (k, v) in [("bevel", self.bevel), ("cells", self.cells), ("smooth", self.smooth)] {
            if let Some(v) = v {
                m.insert(k.into(), v.into());
            }
        }
        if !self.colors.is_empty() {
            m.insert("colors".into(), Value::Object(self.colors.clone()));
        }
        m.insert("animations".into(), self.animations.into());
        m.insert("animSpeed".into(), num(self.anim_speed));
        m.insert("reduceMotion".into(), self.reduce_motion.into());
        m.insert("lang".into(), self.lang.clone().into());
        m.insert("font".into(), self.font.clone().into());
        Value::Object(m)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub theme: Theme,
    pub style: Style,
    pub palette: String,
    pub light: bool,
    pub lang: String,
    pub animations: bool,
    pub anim_speed: f32,
    /// "" is the style's own font
    pub font: String,
}

impl Look {
    /// `light` forces a side (a screenshot of the other one)
    pub fn build(s: &Settings, light: Option<bool>) -> Look {
        let base = Style::of_kind(s.kind);
        let style = Style {
            kind: base.kind,
            corners: s.corners.unwrap_or(base.corners),
            radius: s.radius.unwrap_or(base.radius),
            shadow: s.shadow.unwrap_or(base.shadow),
            bevel: s.bevel.unwrap_or(base.bevel),
            cells: s.cells.unwrap_or(base.cells),
            smooth: s.smooth.unwrap_or(base.smooth),
        };
        let pal: Palette = match s.accent {
            Some(a) => Palette::from(a),
            None => Preset::of(&s.palette).pal,
        };
        let is_light = light.or(s.light).unwrap_or(false);
        // the window is opaque: panels are solid, so the glass is 1 and the readability floor never lifts a plate
        let make = if s.readability_guard { Theme::new } else { Theme::new_unguarded };
        let mut theme = make(pal, s.tint, 1.0, s.lift, s.inner, is_light).dressed(style.kind);
        if !s.colors.is_empty() {
            theme.override_colors(&s.colors);
        }
        if s.high_contrast {
            theme = theme.high_contrast();
        }
        Look {
            theme,
            style,
            palette: if s.accent.is_some() { String::new() } else { Preset::of(&s.palette).id.to_string() },
            light: is_light,
            lang: s.lang.clone(),
            animations: s.animations && !s.lite && !s.reduce_motion,
            anim_speed: s.anim_speed,
            font: s.font.clone(),
        }
    }

    pub fn from_json(v: &Value, light: Option<bool>) -> Look {
        Look::build(&Settings::from_value(v), light)
    }

    /// milliseconds of an animation after the person's speed, 0 when they are off
    pub fn dur(&self, ms: f32) -> f32 {
        if self.animations { ms * self.anim_speed.clamp(0.1, 10.0) } else { 0.0 }
    }
}

impl Default for Look {
    fn default() -> Look {
        Look::build(&Settings::default(), None)
    }
}

/// a key is replaced whole, only colours merge (`style.<module>.json` over `style.json`)
pub fn merge(base: &mut Map<String, Value>, own: Map<String, Value>) {
    for (k, v) in own {
        match (k.as_str(), base.get_mut(&k), v) {
            ("colors", Some(Value::Object(b)), Value::Object(o)) => b.extend(o),
            (_, _, v) => {
                base.insert(k, v);
            }
        }
    }
}

/// the accent of a theme as a colour, for swatches
pub fn swatch(p: &Preset) -> C {
    C::hex(p.pal.accent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nothing_chosen_is_modern_noir_dark() {
        let l = Look::default();
        assert_eq!(l.style.kind, Kind::Modern);
        assert_eq!(l.palette, "noir");
        assert!(!l.light);
        assert_eq!(l.theme.red, C::hex(0xff2a4b), "noir's accent");
    }

    #[test]
    fn a_style_json_of_oxcyde_is_read_as_it_is() {
        let v =
            json!({"preset": "pixel", "palette": "sakura", "light": true, "tint": 0.6, "colors": {"accent": "#112233"}, "lang": "uk", "reduceMotion": true});
        let l = Look::from_json(&v, None);
        assert_eq!(l.style, Style::PIXEL);
        assert_eq!(l.palette, "sakura");
        assert!(l.light && l.theme.light);
        assert_eq!(l.theme.red, C::hex(0x112233), "an own colour wins over the derived one");
        assert_eq!(l.lang, "uk");
        assert!(!l.animations, "reduce motion stops them");
    }

    #[test]
    fn old_names_and_unknown_ones_fall_back_the_way_xcysh_does() {
        assert_eq!(Settings::from_value(&json!({"palette": "dusk"})).palette, "violet");
        assert_eq!(Settings::from_value(&json!({"palette": "no such"})).palette, "noir");
        assert_eq!(Settings::from_value(&json!({"preset": "xcywm"})).kind, Kind::Pixel);
        assert_eq!(Settings::from_value(&json!({"preset": "plain"})).kind, Kind::Modern);
        assert_eq!(Settings::from_value(&json!({"tint": "much"})).tint, 1.0, "a wrong kind takes the default");
        assert_eq!(Settings::from_value(&json!({"tint": 7})).tint, 1.0, "clamped");
    }

    #[test]
    fn settings_survive_a_round_trip_through_the_file() {
        let mut s =
            Settings { kind: Kind::Terminal, palette: "abyss".into(), accent: Some(0x3a9fd0), light: Some(true), tint: 0.4, lift: 0.5, ..Settings::default() };
        s.corners = Some(Corners::Notch);
        s.shadow = Some(Shadow::Hard);
        s.bevel = Some(true);
        let back = Settings::from_value(&s.to_value());
        assert_eq!(back.kind, s.kind);
        assert_eq!(back.accent, s.accent);
        assert_eq!(back.light, s.light);
        assert_eq!((back.tint, back.lift), (0.4, 0.5));
        assert_eq!((back.corners, back.shadow, back.bevel), (s.corners, s.shadow, s.bevel));
        assert_eq!(Look::build(&back, None), Look::build(&s, None));
    }

    #[test]
    fn colours_merge_and_every_other_key_is_replaced_whole() {
        let mut base = json!({"preset": "pixel", "colors": {"bg": "#000000", "text": "#ffffff"}, "tint": 1.0}).as_object().cloned().unwrap();
        let own = json!({"preset": "terminal", "colors": {"text": "#eeeeee"}}).as_object().cloned().unwrap();
        merge(&mut base, own);
        assert_eq!(base["preset"], "terminal");
        assert_eq!(base["colors"], json!({"bg": "#000000", "text": "#eeeeee"}));
        assert_eq!(base["tint"], 1.0);
    }

    #[test]
    fn the_forced_side_wins_over_the_file() {
        let v = json!({"light": false});
        assert!(Look::from_json(&v, Some(true)).light);
    }
}
