// stub of xcywm-px gfx: only the colour type, copied verbatim, so theme.rs compiles unchanged
pub mod gfx {
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct C(pub u32);
impl C {
    pub const fn hex(rgb: u32) -> C {
        C(0xff000000 | rgb)
    }
    pub fn from_f(r: f32, g: f32, b: f32) -> C {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        C(0xff000000 | q(r) << 16 | q(g) << 8 | q(b))
    }
    pub fn a(self) -> u32 {
        self.0 >> 24
    }
    pub fn rgbf(self) -> (f32, f32, f32) {
        (((self.0 >> 16) & 255) as f32 / 255.0, ((self.0 >> 8) & 255) as f32 / 255.0, (self.0 & 255) as f32 / 255.0)
    }
    pub fn alpha(self, a: f32) -> C {
        C(self.0 & 0xffffff | ((a.clamp(0.0, 1.0) * 255.0 + 0.5) as u32) << 24)
    }
    pub fn fade(self, k: f32) -> C {
        C(self.0 & 0xffffff | ((self.a() as f32 * k.clamp(0.0, 1.0) + 0.5) as u32) << 24)
    }
    pub fn lerp(self, o: C, t: f32) -> C {
        let t = t.clamp(0.0, 1.0);
        let ch = |s: u32| {
            let a = ((self.0 >> s) & 255) as f32;
            let b = ((o.0 >> s) & 255) as f32;
            ((a + (b - a) * t + 0.5) as u32) << s
        };
        C(ch(24) | ch(16) | ch(8) | ch(0))
    }
    pub fn hex_str(self) -> String {
        format!("#{:06x}", self.0 & 0xffffff)
    }
    pub fn premul(self) -> u32 {
        let [a, r, g, b] = self.0.to_be_bytes();
        premul_rgba([r, g, b, a])
    }
}

pub fn premul_rgba([r, g, b, a]: [u8; 4]) -> u32 {
    let a = a as u32;
    let m = |v: u8| (v as u32 * a + 127) / 255;
    a << 24 | m(r) << 16 | m(g) << 8 | m(b)
}
pub fn set_shade(_c: C) {}
pub fn set_mark(_a: C, _i: C) {}
}
#[path = "../orig/style.rs"] pub mod style;
#[path = "../orig/theme.rs"] pub mod theme;
use theme::{Palette, Theme, PRESETS};
use style::Kind;
fn hx(c: gfx::C) -> String { format!("{:08x}", c.0) }
fn dump(t: &Theme) -> String {
    let f = |n: &str, c: gfx::C| format!("\"{n}\":\"{}\"", hx(c));
    format!("{{{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},\"glass\":{},\"plate_floor\":{},\"light\":{}}}",
        f("bg",t.bg),f("panel",t.panel),f("surface",t.surface),f("surface_hi",t.surface_hi),f("code_bg",t.code_bg),f("border",t.border),f("dim",t.dim),
        f("red",t.red),f("two",t.two),f("blood",t.blood),f("glow",t.glow),f("ember",t.ember),f("selection",t.selection),f("text",t.text),
        f("text_dim",t.text_dim),f("text_faint",t.text_faint),f("on_accent",t.on_accent),f("text_hi",t.text_hi),f("shade",t.shade),f("ok",t.ok),f("warn",t.warn),
        // err is last of the colours
        t.glass, t.plate_floor, t.light).replacen("\"glass\"", &format!("{},\"glass\"", f("err", t.err)), 1)
}
fn main() {
    let mut rows: Vec<String> = vec![];
    let kinds = [("pixel", Kind::Pixel), ("terminal", Kind::Terminal), ("modern", Kind::Modern)];
    // the defaults of a style (look.rs: tint 1, glass .55, lift 0, inner 1), every palette, dark and light
    for p in PRESETS { for light in [false, true] { for (kn, k) in kinds {
        let t = Theme::new(p.pal, 1.0, 0.55, 0.0, 1.0, light).dressed(k);
        rows.push(format!("{{\"case\":\"preset\",\"id\":\"{}\",\"style\":\"{kn}\",\"light\":{light},\"tint\":1.0,\"glass\":0.55,\"lift\":0.0,\"inner\":1.0,\"theme\":{}}}", p.id, dump(&t)));
    }}}
    // sliders moved
    for p in PRESETS { for light in [false, true] {
        let t = Theme::new(p.pal, 0.5, 0.9, 0.5, 0.7, light).dressed(Kind::Modern);
        rows.push(format!("{{\"case\":\"sliders\",\"id\":\"{}\",\"style\":\"modern\",\"light\":{light},\"tint\":0.5,\"glass\":0.9,\"lift\":0.5,\"inner\":0.7,\"theme\":{}}}", p.id, dump(&t)));
    }}
    // own accents, and the unguarded and high-contrast variants
    for acc in [0x3a9fd0u32, 0xc4161c, 0xa78bfa, 0x202020, 0xf0f0f0, 0x3584e4] { for light in [false, true] {
        let t = Theme::new(acc, 1.0, 0.55, 0.0, 1.0, light).dressed(Kind::Pixel);
        rows.push(format!("{{\"case\":\"accent\",\"accent\":\"{:06x}\",\"style\":\"pixel\",\"light\":{light},\"tint\":1.0,\"glass\":0.55,\"lift\":0.0,\"inner\":1.0,\"theme\":{}}}", acc, dump(&t)));
        let t = Theme::new_unguarded(acc, 1.0, 0.55, 0.0, 1.0, light).dressed(Kind::Pixel);
        rows.push(format!("{{\"case\":\"unguarded\",\"accent\":\"{:06x}\",\"style\":\"pixel\",\"light\":{light},\"tint\":1.0,\"glass\":0.55,\"lift\":0.0,\"inner\":1.0,\"theme\":{}}}", acc, dump(&t)));
    }}
    for p in PRESETS { for light in [false, true] {
        let t = Theme::new(p.pal, 1.0, 0.55, 0.0, 1.0, light).dressed(Kind::Terminal).high_contrast();
        rows.push(format!("{{\"case\":\"high_contrast\",\"id\":\"{}\",\"style\":\"terminal\",\"light\":{light},\"tint\":1.0,\"glass\":0.55,\"lift\":0.0,\"inner\":1.0,\"theme\":{}}}", p.id, dump(&t)));
    }}
    // the palettes themselves, and the 'plain' neutral accent derivation
    let pal: Vec<String> = PRESETS.iter().map(|p| { let Palette{bg,ink,accent,second,alert}=p.pal; format!("{{\"id\":\"{}\",\"name\":\"{}\",\"pal\":[\"{:06x}\",\"{:06x}\",\"{:06x}\",\"{:06x}\",\"{:06x}\"]}}", p.id, p.name, bg,ink,accent,second,alert) }).collect();
    let derived: Vec<String> = [0x3a9fd0u32,0xc4161c,0x3584e4].iter().map(|a| { let p: Palette = (*a).into(); format!("{{\"accent\":\"{:06x}\",\"bg\":\"{:06x}\",\"ink\":\"{:06x}\",\"second\":\"{:06x}\",\"alert\":\"{:06x}\"}}", a, p.bg, p.ink, p.second, p.alert) }).collect();
    println!("{{\"source\":\"xcywm-px theme.rs + style.rs, compiled unchanged\",\"presets\":[{}],\"derived\":[{}],\"themes\":[\n{}\n]}}", pal.join(","), derived.join(","), rows.join(",\n"));
    let _ = serde_json::Value::Null;
}
