// Ported from xcywm-px (oxcyde, MIT): `shell/px/src/theme.rs`. The maths is the original's, line for line, so that every theme, dark
// and light, in every style comes out the same colour as in xcysh; `tests/oracle.rs` compiles the original and compares all of it.
// What changed: `C` lives in `color`, the process-wide `apply` (it set canvas globals) is gone, and there is no neutral `plain` style.
use crate::color::C;
use crate::style::Kind;
/// what a theme is made of; every shade the programs draw with follows from these, dark and light
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: u32,
    pub ink: u32,
    pub accent: u32,
    pub second: u32, // the other series of a graph, a mark that is not a selection
    pub alert: u32,  // never the accent: a dangerous button does not look like a selected one
}
/// the person's own accent, or the wallpaper's
impl From<u32> for Palette {
    fn from(accent: u32) -> Palette {
        let two = scale_v(from_hsv((hsv(C::hex(accent).rgbf().into()).0 + 0.42).fract(), 0.4, 0.8), 1.0);
        Palette { bg: 0x080709, ink: 0xf2eff0, accent, second: two.0 & 0xff_ffff, alert: 0xf07a6a }
    }
}
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub pal: Palette,
}
const fn preset(id: &'static str, name: &'static str, [bg, ink, accent, second, alert]: [u32; 5]) -> Preset {
    Preset { id, name, pal: Palette { bg, ink, accent, second, alert } }
}
/// the palettes of the xcyOS site; the first is the default
pub const PRESETS: &[Preset] = &[
    preset("noir", "нуар", [0x08090c, 0xeceff4, 0xff2a4b, 0xa9b4c6, 0xffb05c]),
    preset("phosphor", "фосфор", [0x000000, 0xffffff, 0x7fd18b, 0xbe9e76, 0xe2847a]),
    preset("amber", "янтарь", [0x060300, 0xfff3df, 0xe0ae62, 0x8fb48a, 0xee8264]),
    preset("ice", "лёд", [0x010408, 0xeef7ff, 0x93bde0, 0xd6c08a, 0xec8f98]),
    preset("violet", "фиолет", [0x04020a, 0xf6f1ff, 0xa78bfa, 0x7fcfb4, 0xf28aa6]),
    preset("ember", "угли", [0x070301, 0xfff2e8, 0xe69a62, 0x7fb0b5, 0xff7a66]),
    preset("mono", "моно", [0x000000, 0xffffff, 0xcfcfcf, 0x9f9f9f, 0xe8e8e8]),
    preset("acid", "кислота", [0x030500, 0xfbffe9, 0xc4ee4f, 0xff7ad1, 0xff7f6b]),
    preset("neon", "неон", [0x06010b, 0xfdefff, 0xff79d2, 0x5fe3f7, 0xffb05c]),
    preset("sakura", "сакура", [0x060305, 0xfff4f8, 0xf5b5cb, 0xa8cf9a, 0xf58c86]),
    preset("blood", "кровь", [0x070000, 0xffeceb, 0xf5736b, 0xd9b277, 0xffa23f]),
    preset("arctic", "арктика", [0x070b11, 0xe6eef8, 0xa6c291, 0x88c0d0, 0xdd8790]),
    preset("moss", "мох", [0x040602, 0xf3ecd8, 0xaebb6a, 0xdca55c, 0xea7f63]),
    preset("midnight", "полночь", [0x03081a, 0xedf1ff, 0xeac374, 0x7da5f5, 0xf58792]),
    preset("abyss", "бездна", [0x000b0c, 0xe4fffb, 0x56dcc0, 0xff9e83, 0xff7d8c]),
];
impl Preset {
    /// also by the names files had before these themes; an unknown one is the default
    pub fn of(id: &str) -> &'static Preset {
        let id = match id {
            "xcywm" | "dusk" => "violet",
            "ash" => "mono",
            "venom" => "acid",
            id => id,
        };
        PRESETS.iter().find(|p| p.id == id).unwrap_or(&PRESETS[0])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub bg: C,
    pub panel: C,
    pub surface: C,
    pub surface_hi: C,
    pub code_bg: C,
    pub border: C,
    pub dim: C,
    pub red: C, // the accent
    pub two: C,
    pub blood: C,
    pub glow: C,
    pub ember: C,
    pub selection: C,
    pub text: C,
    pub text_dim: C,
    pub text_faint: C,
    pub on_accent: C,
    pub text_hi: C, // hover, selected
    pub shade: C,
    pub ok: C,
    pub warn: C,
    pub err: C, // red whatever the accent, never like a selected thing
    pub glass: f32,
    pub plate_floor: f32, // `GLASS_FLOOR`, 0 with the guard off
    pub light: bool,
}
pub const WHITE: C = C(0xffffffff);
pub const CLEAR: C = C(0);
/// each 0..1, the hue too
pub fn hsv([r, g, b]: [f32; 3]) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

pub fn from_hsv(h: f32, s: f32, v: f32) -> C {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match (i as i32).rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    C::from_f(r, g, b)
}

/// Qt.lighter / darker: HSV value, the excess from saturation
pub fn scale_v(c: C, k: f32) -> C {
    let (h, mut s, mut v) = hsv(c.rgbf().into());
    v *= k;
    if v > 1.0 {
        s = (s - (v - 1.0)).max(0.0);
        v = 1.0;
    }
    from_hsv(h, s, v)
}

/// WCAG 2.x
pub fn luminance(c: C) -> f32 {
    let (r, g, b) = c.rgbf();
    let f = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
}

/// WCAG: 1 to 21
pub fn contrast(a: C, b: C) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// binary search against the hardest background
fn lift_to(fg: C, bgs: &[C], ratio: f32, toward: C) -> C {
    let worst = |c: C| bgs.iter().map(|b| contrast(c.alpha(1.0), b.alpha(1.0))).fold(f32::MAX, f32::min);
    let fg = fg.alpha(1.0);
    if worst(fg) >= ratio {
        return fg;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..16 {
        let mid = (lo + hi) / 2.0;
        if worst(fg.lerp(toward, mid)) >= ratio {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    fg.lerp(toward, hi)
}
pub const GLASS_FLOOR: f32 = 0.86; // K-12: below these, text on a bright or busy wallpaper was 1.2-2:1 (`tools/readability.py`).
pub const PLATE_FLOOR: f32 = 0.9;
const DIM_MIN: f32 = 8.0;
const FAINT_MIN: f32 = 7.0;
const INK_MIN: f32 = 6.4; // coloured text: higher bleaches a deep accent
pub fn lightness(c: C) -> f32 {
    let (r, g, b) = c.rgbf();
    (r.max(g).max(b) + r.min(g).min(b)) / 2.0
}

pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(h, 16).ok()
}

impl Theme {
    /// lift: raise dark backgrounds toward graphite; inner: density of cards (0.2 clear, 1 solid)
    pub fn new(pal: impl Into<Palette>, tint: f32, glass: f32, lift: f32, inner: f32, light: bool) -> Theme {
        Theme::build(pal, tint, glass, lift, inner, light).readable()
    }
    /// settings → colors → «readability guard» off
    pub fn new_unguarded(pal: impl Into<Palette>, tint: f32, glass: f32, lift: f32, inner: f32, light: bool) -> Theme {
        let mut t = Theme::build(pal, tint, glass, lift, inner, light);
        t.plate_floor = 0.0;
        t
    }
    /// quiet text moves toward the text colour only as far as the floor needs
    fn readable(mut self) -> Theme {
        self.text_dim = self.lifted(self.text_dim, DIM_MIN);
        self.text_faint = self.lifted(self.text_faint, FAINT_MIN);
        self
    }
    fn lifted(&self, c: C, ratio: f32) -> C {
        let bgs = [self.bg, self.panel, self.surface.alpha(1.0), self.surface_hi.alpha(1.0), self.code_bg.alpha(1.0)];
        lift_to(c, &bgs, ratio, if self.light { C::hex(0x000000) } else { WHITE })
    }
    pub fn accent_text(&self) -> C {
        self.legible(self.red)
    }
    pub fn legible(&self, c: C) -> C {
        if self.plate_floor == 0.0 {
            return c;
        }
        self.lifted(c, INK_MIN)
    }
    pub fn over(fill: C) -> C {
        let dark = C::hex(0x0b0909);
        if contrast(fill, dark) > contrast(fill, WHITE) { dark } else { WHITE }
    }
    fn build(pal: impl Into<Palette>, tint: f32, glass: f32, lift: f32, inner: f32, light: bool) -> Theme {
        if light {
            return Theme::light(pal, tint, glass, lift, inner);
        }
        let p = pal.into();
        let (base, ink, a) = (C::hex(p.bg), C::hex(p.ink), C::hex(p.accent));
        let bg = base.lerp(ink, 0.008 + 0.11 * lift.clamp(0.0, 1.0));
        let up = |ink_k: f32, accent_k: f32| bg.lerp(ink, ink_k).lerp(a, accent_k * tint);
        let inner = inner.clamp(0.2, 1.0);
        let panel = up(0.03, 0.006);
        Theme {
            bg,
            panel,
            surface: up(0.055, 0.01).alpha(inner),
            surface_hi: up(0.1, 0.03).alpha(inner.max(0.5)),
            code_bg: bg.lerp(C::hex(0x000000), 0.35).alpha(inner),
            border: up(0.15, 0.05),
            dim: up(0.27, 0.16),
            red: a,
            two: C::hex(p.second),
            blood: scale_v(a, 1.0 / 1.6),
            glow: scale_v(a, 1.0 / 1.15),
            ember: scale_v(a, 1.3),
            selection: bg.lerp(a, 0.4),
            text: ink.lerp(bg, 0.06),
            text_dim: ink.lerp(bg, 0.4),
            text_faint: ink.lerp(bg, 0.58),
            on_accent: if lightness(a) > 0.55 { bg } else { WHITE },
            text_hi: ink.lerp(WHITE, 0.6),
            shade: C(0xb4000000),
            ok: C::hex(0x78c878),
            warn: C::hex(0xf2c94c),
            err: C::hex(p.alert),
            glass,
            plate_floor: GLASS_FLOOR,
            light: false,
        }
    }
    /// The accent darkens until readable; "brighter" means deeper here. lift: how much to grey the white.
    fn light(pal: impl Into<Palette>, tint: f32, glass: f32, lift: f32, inner: f32) -> Theme {
        let p = pal.into();
        // a pastel darkened as it is turns to mud: it takes more colour first
        let deep = |c: u32| {
            let (h, s, v) = hsv(C::hex(c).rgbf().into());
            let s = if s < 0.06 { s } else { (s * 1.5).clamp(0.5, 0.85).max(s) };
            (0..40).map(|i| from_hsv(h, s, v * 0.96f32.powi(i))).find(|c| contrast(*c, WHITE) >= 4.6).unwrap_or(C::hex(p.ink))
        };
        let (src, a, text) = (C::hex(p.accent), deep(p.accent), C::hex(p.bg).lerp(C::hex(p.ink), 0.06));
        let paper = C::hex(p.ink).lerp(WHITE, 0.35).lerp(src, 0.03 * tint);
        let bg = paper.lerp(text, 0.02 + 0.12 * lift.clamp(0.0, 1.0));
        let up = |ink_k: f32, accent_k: f32| bg.lerp(text, ink_k).lerp(src, accent_k * tint);
        let inner = inner.clamp(0.2, 1.0);
        let panel = up(0.028, 0.03);
        Theme {
            bg,
            panel,
            surface: up(0.065, 0.05).alpha(inner),
            surface_hi: up(0.12, 0.08).alpha(inner.max(0.5)),
            code_bg: bg.lerp(WHITE, 0.6).alpha(inner),
            border: up(0.2, 0.12),
            dim: up(0.34, 0.25),
            red: a,
            two: deep(p.second),
            blood: scale_v(a, 1.0 / 1.35),
            glow: scale_v(a, 1.0 / 1.1),
            ember: scale_v(a, 0.82),
            selection: bg.lerp(src, 0.35),
            text,
            text_dim: text.lerp(bg, 0.32),
            text_faint: text.lerp(bg, 0.45),
            on_accent: WHITE,
            text_hi: C::hex(0x000000),
            shade: text.alpha(0.32),
            ok: C::hex(0x2e8b3a),
            warn: C::hex(0xb86a00),
            err: deep(p.alert),
            glass,
            plate_floor: GLASS_FLOOR,
            light: true,
        }
    }
    /// the same palette in the voice of a style: how loud its lines and selections are
    pub fn dressed(mut self, kind: Kind) -> Theme {
        let on = |k: f32| self.panel.lerp(self.red, k);
        match kind {
            Kind::Pixel => (self.border, self.dim) = (on(0.3), on(0.45)),
            Kind::Terminal => (self.border, self.dim, self.blood, self.selection) = (self.panel.lerp(self.text, 0.3), on(0.5), on(0.34), on(0.34)),
            Kind::Modern => (self.blood, self.selection) = (on(0.2), on(0.2)),
        }
        self
    }
    fn slots(&mut self) -> [(&'static str, &mut C); 21] {
        [
            ("bg", &mut self.bg),
            ("panel", &mut self.panel),
            ("surface", &mut self.surface),
            ("surfaceHi", &mut self.surface_hi),
            ("codeBg", &mut self.code_bg),
            ("border", &mut self.border),
            ("dim", &mut self.dim),
            ("accent", &mut self.red),
            ("second", &mut self.two),
            ("deep", &mut self.blood),
            ("glow", &mut self.glow),
            ("bright", &mut self.ember),
            ("selection", &mut self.selection),
            ("text", &mut self.text),
            ("textDim", &mut self.text_dim),
            ("textFaint", &mut self.text_faint),
            ("onAccent", &mut self.on_accent),
            ("textHi", &mut self.text_hi),
            ("ok", &mut self.ok),
            ("warn", &mut self.warn),
            ("err", &mut self.err),
        ]
    }
    pub fn override_colors(&mut self, colors: &serde_json::Map<String, serde_json::Value>) {
        for (k, slot) in self.slots() {
            if let Some(c) = colors.get(k).and_then(|v| v.as_str()).and_then(parse_hex) {
                *slot = C::hex(c);
            }
        }
        // the guard has the last word (plate_floor 0: unguarded)
        if self.plate_floor > 0.0 {
            *self = self.readable();
        }
    }
    pub fn high_contrast(mut self) -> Theme {
        let toward = if self.light { C::hex(0x000000) } else { WHITE };
        self.glass = 1.0;
        for c in [&mut self.surface, &mut self.surface_hi, &mut self.code_bg] {
            *c = c.alpha(1.0);
        }
        let bgs = [self.bg, self.panel, self.surface, self.surface_hi, self.code_bg];
        for (c, ratio) in [(&mut self.text, 10.0), (&mut self.text_dim, 7.0), (&mut self.text_hi, 12.0)] {
            *c = lift_to(*c, &bgs, ratio, toward);
        }
        for c in [&mut self.text_faint, &mut self.red, &mut self.ember, &mut self.ok, &mut self.warn] {
            *c = lift_to(*c, &bgs, 4.5, toward);
        }
        // >= 3:1, WCAG for component edges
        for c in [&mut self.border, &mut self.dim] {
            *c = lift_to(*c, &bgs, 3.0, toward);
        }
        // white or black, whichever contrasts more
        self.on_accent = if contrast(WHITE, self.red) >= contrast(C::hex(0x000000), self.red) { WHITE } else { C::hex(0x000000) };
        self
    }
    pub fn glass_bg(&self) -> C {
        self.bg.alpha(self.glass.max(self.plate_floor))
    }
    pub fn glass_panel(&self) -> C {
        self.panel.alpha((self.glass.max(self.plate_floor) + 0.08).min(1.0))
    }
    /// outline, then dark to light
    pub fn icon_ramp(&self) -> [u32; 5] {
        // the same in both themes
        if self.light {
            [self.text.0 | 0xff000000, self.blood.0, self.red.0, scale_v(self.red, 1.3).0, self.code_bg.0 | 0xff000000]
        } else {
            [self.code_bg.0 | 0xff000000, self.blood.0, self.red.0, self.ember.0, self.text.0 | 0xff000000]
        }
    }
    pub fn palette_json(mut self) -> String {
        let mut body: Vec<String> = self.slots().iter().map(|(k, c)| format!("  \"{k}\": \"{}\"", c.hex_str())).collect();
        body.push(format!("  \"mode\": \"{}\"", if self.light { "light" } else { "dark" }));
        format!("{{\n{}\n}}\n", body.join(",\n"))
    }
}
#[cfg(test)]
mod contrast_tests {
    use super::*;
    fn worst(fg: C, t: &Theme) -> f32 {
        [t.bg, t.panel, t.surface, t.surface_hi, t.code_bg].iter().map(|b| contrast(fg.alpha(1.0), b.alpha(1.0))).fold(f32::MAX, f32::min)
    }
    #[test]
    fn text_in_the_accent_is_readable_in_every_palette() {
        for light in [false, true] {
            for accent in [0xa78bfa, 0xc4161c, 0x3584e4, 0x202020, 0xf0f0f0] {
                let t = Theme::new(accent, 0.6, 0.8, 0.0, 0.7, light);
                for bg in [t.bg, t.panel, t.surface, t.surface_hi, t.code_bg] {
                    let c = contrast(t.accent_text(), bg.alpha(1.0));
                    assert!(c >= INK_MIN - 0.05, "{accent:06x} light={light}: {c}");
                }
            }
        }
        let free = Theme::new_unguarded(0x202020, 0.6, 0.8, 0.0, 0.7, false);
        assert!(free.accent_text() == free.red, "the guard is off");
    }
    #[test]
    fn contrast_matches_the_wcag_reference_values() {
        assert!((contrast(C::hex(0x000000), WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(WHITE, WHITE) - 1.0).abs() < 0.001);
        // #767676 on white is the known 4.5:1 threshold
        assert!((contrast(C::hex(0x767676), WHITE) - 4.54).abs() < 0.05);
    }
    #[test]
    fn high_contrast_meets_the_table_for_every_palette_dark_and_light() {
        for light in [false, true] {
            for p in PRESETS {
                let t = Theme::new(p.pal, 1.0, 0.55, 0.0, 1.0, light).high_contrast();
                let who = format!("{} {}", p.id, if light { "light" } else { "dark" });
                for (name, c, need) in [
                    ("text", t.text, 10.0),
                    ("text_dim", t.text_dim, 7.0),
                    ("text_faint", t.text_faint, 4.5),
                    ("accent", t.red, 4.5),
                    ("ember", t.ember, 4.5),
                    ("ok", t.ok, 4.5),
                    ("warn", t.warn, 4.5),
                    ("border", t.border, 3.0),
                ] {
                    let got = worst(c, &t);
                    assert!(got >= need - 0.05, "{who}: {name} has {got:.2}:1, needs {need}:1");
                }
                assert!(contrast(t.on_accent, t.red) >= 4.5, "{who}: text on the accent");
                assert_eq!(t.surface.a(), 255, "{who}: surfaces are opaque");
            }
        }
    }
    #[test]
    fn colours_that_already_pass_are_left_alone() {
        let t = Theme::new(0xa78bfa, 1.0, 0.55, 0.0, 1.0, false);
        let hc = t.high_contrast();
        assert!(worst(hc.text, &hc) >= 10.0);
        let again = hc.high_contrast();
        assert_eq!(again.text.0, hc.text.0, "applying it twice changes nothing");
    }
    #[test]
    fn user_colours_cannot_take_the_quiet_text_under_the_floor() {
        let colors: serde_json::Map<String, serde_json::Value> = serde_json::from_str(
            r##"{"bg":"#202020","panel":"#202020","surface":"#202020","surfaceHi":"#202020","codeBg":"#202020","textDim":"#2a2a2a","textFaint":"#262626"}"##,
        )
        .unwrap();
        let mut guarded = Theme::new(0xa78bfa, 1.0, 0.55, 0.0, 1.0, false);
        guarded.override_colors(&colors);
        assert!(worst(guarded.text_dim, &guarded) >= DIM_MIN - 0.05, "{}", worst(guarded.text_dim, &guarded));
        assert!(worst(guarded.text_faint, &guarded) >= FAINT_MIN - 0.05);
        let mut free = Theme::new_unguarded(0xa78bfa, 1.0, 0.55, 0.0, 1.0, false);
        free.override_colors(&colors);
        assert_eq!(free.text_dim.0, C::hex(0x2a2a2a).0, "with the guard off the colours are the person's own");
    }
    #[test]
    fn the_dark_icon_outline_is_opaque_at_low_card_density() {
        let t = Theme::new(0xa78bfa, 1.0, 0.55, 0.0, 0.2, false);
        assert!(t.code_bg.a() < 255);
        assert_eq!(t.icon_ramp()[0] >> 24, 255);
    }
}
