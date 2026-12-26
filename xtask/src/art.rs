//! `cargo xtask art`: the pictures in docs/art, drawn from the real theme maths (evo-theme), so a README picture is a colour the app
//! really shows. Everything is hand-built SVG: dot-matrix lettering from a 5x7 table, no font needed, no raster, animation in CSS so
//! that a reader who asks for reduced motion gets a still picture.

#![allow(clippy::too_many_arguments)] // drawing helpers take positions and colours

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use evo_theme::{C, Kind, Look, PRESETS, Settings, Theme};

const MONO: &str = "ui-monospace,'SFMono-Regular','Geist Mono',Menlo,Consolas,'DejaVu Sans Mono',monospace";
const SANS: &str = "'Geist',Inter,ui-sans-serif,system-ui,'Segoe UI',Roboto,sans-serif";

pub fn run(root: &Path) -> Result<(), String> {
    let dir = root.join("docs/art");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let files: [(&str, String); 10] = [
        ("banner", banner()),
        ("styles", styles()),
        ("themes", themes()),
        ("scope", scope()),
        ("architecture", architecture(root)),
        ("proof", proof(root)),
        ("zen", zen()),
        ("divider", divider()),
        ("logo", logo()),
        ("look-contract", look_contract()),
    ];
    for (name, svg) in files {
        fs::write(dir.join(format!("{name}.svg")), svg).map_err(|e| e.to_string())?;
        println!("docs/art/{name}.svg");
    }
    Ok(())
}

// ---- small things --------------------------------------------------------------------------------------------------------------

fn look(kind: Kind, theme: &str, light: bool) -> Look {
    Look::build(&Settings { kind, palette: theme.to_string(), light: Some(light), ..Settings::default() }, None)
}

fn n(v: f32) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// ` fill="#rrggbb" fill-opacity=".8"`
fn paint(attr: &str, c: C) -> String {
    let a = c.a();
    if a >= 255 { format!(" {attr}=\"{}\"", c.hex_str()) } else { format!(" {attr}=\"{}\" {attr}-opacity=\"{}\"", c.hex_str(), n(a as f32 / 255.0)) }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

const CSS: &str = "\
.sweep{animation:sweep 6s cubic-bezier(.55,0,.45,1) infinite}\
@keyframes sweep{0%{transform:translateX(-260px)}55%,100%{transform:translateX(1000px)}}\
.blink{animation:blink 1.1s steps(1) infinite}\
@keyframes blink{50%{opacity:0}}\
.flow{stroke-dasharray:5 7;animation:flow 1.1s linear infinite}\
@keyframes flow{to{stroke-dashoffset:-12}}\
.pulse{animation:pulse 2.6s ease-in-out infinite}\
@keyframes pulse{50%{opacity:.3}}\
.scan{animation:scan 2.4s ease-in-out infinite}\
@keyframes scan{0%,100%{opacity:.25}50%{opacity:1}}\
.draw{stroke-dasharray:var(--l);stroke-dashoffset:var(--l);animation:draw 1.6s ease-out forwards}\
@keyframes draw{to{stroke-dashoffset:0}}\
.wave{animation:wave 9s linear infinite}\
@keyframes wave{to{transform:translateX(-120px)}}\
@media (prefers-reduced-motion:reduce){*{animation:none!important}.draw{stroke-dashoffset:0}}";

struct Svg {
    w: f32,
    h: f32,
    defs: String,
    body: String,
}

impl Svg {
    fn new(w: f32, h: f32) -> Svg {
        Svg { w, h, defs: String::new(), body: String::new() }
    }
    fn raw(&mut self, s: &str) {
        self.body.push_str(s);
        self.body.push('\n');
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: C) {
        let _ = writeln!(self.body, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{}/>", n(x), n(y), n(w), n(h), paint("fill", c));
    }
    fn rect_class(&mut self, x: f32, y: f32, w: f32, h: f32, c: C, class: &str, delay: f32) {
        let _ = writeln!(
            self.body,
            "<rect class=\"{class}\" style=\"animation-delay:{}s\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{}/>",
            n(delay),
            n(x),
            n(y),
            n(w),
            n(h),
            paint("fill", c)
        );
    }
    fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, c: C, s: f32) {
        // inside the box, like a border in the app
        self.rect(x, y, w, s, c);
        self.rect(x, y + h - s, w, s, c);
        self.rect(x, y + s, s, h - 2.0 * s, c);
        self.rect(x + w - s, y + s, s, h - 2.0 * s, c);
    }
    fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, c: C, w: f32, extra: &str) {
        let _ = writeln!(
            self.body,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{} stroke-width=\"{}\" {extra}/>",
            n(x1),
            n(y1),
            n(x2),
            n(y2),
            paint("stroke", c),
            n(w)
        );
    }
    fn path(&mut self, d: &str, fill: Option<C>, stroke: Option<(C, f32)>, extra: &str) {
        let mut a = String::new();
        match fill {
            Some(c) => a.push_str(&paint("fill", c)),
            None => a.push_str(" fill=\"none\""),
        }
        if let Some((c, w)) = stroke {
            a.push_str(&paint("stroke", c));
            let _ = write!(a, " stroke-width=\"{}\"", n(w));
        }
        let _ = writeln!(self.body, "<path d=\"{d}\"{a} {extra}/>");
    }
    fn poly(&mut self, pts: &[(f32, f32)], c: C) {
        let d: String =
            pts.iter().enumerate().map(|(i, (x, y))| format!("{}{} {}", if i == 0 { "M" } else { "L" }, n(*x), n(*y))).collect::<Vec<_>>().join("") + "Z";
        self.path(&d, Some(c), None, "");
    }
    fn circle(&mut self, x: f32, y: f32, r: f32, c: C) {
        let _ = writeln!(self.body, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"{}/>", n(x), n(y), n(r), paint("fill", c));
    }
    fn text(&mut self, x: f32, y: f32, s: &str, c: C, size: f32, family: &str, extra: &str) {
        let _ = writeln!(
            self.body,
            "<text x=\"{}\" y=\"{}\" font-family=\"{family}\" font-size=\"{}\"{} {extra}>{}</text>",
            n(x),
            n(y),
            n(size),
            paint("fill", c),
            esc(s)
        );
    }
    fn mono(&mut self, x: f32, y: f32, s: &str, c: C, size: f32) {
        self.text(x, y, s, c, size, MONO, "xml:space=\"preserve\"");
    }
    /// pixel lettering from the 5x7 table: one rect per run of lit cells
    fn pixel_text(&mut self, x: f32, y: f32, s: &str, u: f32, c: C) {
        let cells = text_cells(s);
        let cols = cells.iter().map(|(cx, _)| *cx).max().map_or(0, |m| m + 1);
        for row in 0..7 {
            let mut col = 0;
            while col < cols {
                if cells.contains(&(col, row)) {
                    let start = col;
                    while col < cols && cells.contains(&(col, row)) {
                        col += 1;
                    }
                    self.rect(x + start as f32 * u, y + row as f32 * u, (col - start) as f32 * u, u, c);
                } else {
                    col += 1;
                }
            }
        }
    }

    fn finish(self, title: &str, desc: &str) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" role=\"img\" aria-labelledby=\"t d\">\n<title id=\"t\">{}</title>\n<desc id=\"d\">{}</desc>\n<style>{CSS}</style>\n<defs>\n{}</defs>\n<g shape-rendering=\"crispEdges\">\n{}</g>\n</svg>\n",
            esc(title),
            esc(desc),
            self.defs,
            self.body,
            w = n(self.w),
            h = n(self.h)
        )
    }
}

// ---- the 5x7 table ---------------------------------------------------------------------------------------------------------------

#[rustfmt::skip]
const FONT: &[(char, [u8; 7])] = &[
    (' ', [0, 0, 0, 0, 0, 0, 0]),
    ('A', [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('B', [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110]),
    ('C', [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110]),
    ('D', [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110]),
    ('E', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111]),
    ('F', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('G', [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111]),
    ('H', [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('I', [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111]),
    ('J', [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100]),
    ('K', [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001]),
    ('L', [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111]),
    ('M', [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001]),
    ('N', [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001]),
    ('O', [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('P', [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('Q', [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101]),
    ('R', [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001]),
    ('S', [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110]),
    ('T', [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('U', [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('V', [0b10001, 0b10001, 0b01010, 0b01010, 0b01010, 0b00100, 0b00100]),
    ('W', [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001]),
    ('X', [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001]),
    ('Y', [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('Z', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111]),
    ('0', [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110]),
    ('1', [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('2', [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111]),
    ('3', [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110]),
    ('4', [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010]),
    ('5', [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110]),
    ('6', [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110]),
    ('7', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000]),
    ('8', [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110]),
    ('9', [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100]),
    ('-', [0, 0, 0, 0b11111, 0, 0, 0]),
    ('.', [0, 0, 0, 0, 0, 0b01100, 0b01100]),
    (',', [0, 0, 0, 0, 0, 0b00100, 0b01000]),
    (':', [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0]),
    ('/', [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000]),
    ('[', [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110]),
    (']', [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110]),
    ('+', [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0]),
    ('=', [0, 0, 0b11111, 0, 0b11111, 0, 0]),
    ('_', [0, 0, 0, 0, 0, 0, 0b11111]),
    ('*', [0, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0]),
    ('>', [0b10000, 0b01000, 0b00100, 0b00010, 0b00100, 0b01000, 0b10000]),
    ('<', [0b00001, 0b00010, 0b00100, 0b01000, 0b00100, 0b00010, 0b00001]),
    ('%', [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011]),
    ('#', [0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010]),
    ('x', [0, 0, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001]),
];

fn glyph(ch: char) -> [u8; 7] {
    let up = ch.to_ascii_uppercase();
    FONT.iter().find(|(c, _)| *c == ch).or_else(|| FONT.iter().find(|(c, _)| *c == up)).map_or([0; 7], |(_, g)| *g)
}

/// (column, row) of every lit cell; six columns to a letter
fn text_cells(s: &str) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    for (i, ch) in s.chars().enumerate() {
        for (row, bits) in glyph(ch).iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    v.push((i * 6 + col, row));
                }
            }
        }
    }
    v
}

fn text_width(s: &str, u: f32) -> f32 {
    (s.chars().count() as f32 * 6.0 - 1.0) * u
}

// ---- boxes in the three styles ---------------------------------------------------------------------------------------------------

/// pixel look at art scale: one app pixel is `PX` here
const PX: f32 = 2.0;

fn notch_pts(x: f32, y: f32, w: f32, h: f32, k: f32) -> Vec<(f32, f32)> {
    vec![
        (x + k, y),
        (x + w - k, y),
        (x + w - k, y + k),
        (x + w, y + k),
        (x + w, y + h - k),
        (x + w - k, y + h - k),
        (x + w - k, y + h),
        (x + k, y + h),
        (x + k, y + h - k),
        (x, y + h - k),
        (x, y + k),
        (x + k, y + k),
    ]
}

impl Svg {
    fn notched(&mut self, x: f32, y: f32, w: f32, h: f32, k: f32, c: C) {
        self.poly(&notch_pts(x, y, w, h, k), c);
    }

    /// what `Cv::pxbox` does, for the style of `l`
    fn pxbox(&mut self, x: f32, y: f32, w: f32, h: f32, fill: C, outline: C, shadow: f32, l: &Look, bevel: bool) {
        let t = l.theme;
        match l.style.kind {
            Kind::Pixel => {
                let (k, s) = (2.0 * PX, PX);
                if shadow > 0.0 {
                    self.notched(x + shadow * PX, y + shadow * PX, w, h, k, t.shade);
                }
                self.notched(x, y, w, h, k, outline);
                self.notched(x + s, y + s, w - 2.0 * s, h - 2.0 * s, k - s, fill);
                if bevel {
                    let hi = fill.lerp(C(0xffffffff), 0.22);
                    let lo = fill.lerp(C(0xff000000), 0.45);
                    self.rect(x + k, y + s, w - 2.0 * k, s, hi);
                    self.rect(x + s, y + k, s, h - 2.0 * k, hi);
                    self.rect(x + k, y + h - 2.0 * s, w - 2.0 * k, s, lo);
                    self.rect(x + w - 2.0 * s, y + k, s, h - 2.0 * k, lo);
                }
            }
            Kind::Terminal => {
                self.rect(x, y, w, h, fill);
                self.frame(x, y, w, h, outline, 1.0);
            }
            Kind::Modern => {
                if shadow > 0.0 {
                    let spread = (shadow * 3.0) as i32;
                    for i in (1..=spread).rev() {
                        let k = (spread - i + 1) as f32 / spread as f32;
                        let ring = t.shade.fade(0.55 * k * k);
                        let f = i as f32;
                        self.frame(x - f, y - f, w + 2.0 * f, h + 2.0 * f, ring, 1.0);
                    }
                }
                self.rect(x, y, w, h, fill);
                self.frame(x, y, w, h, outline, 1.0);
                if shadow >= 3.0 {
                    self.rect(x, y, w, 1.0, t.red.alpha(0.8));
                    if w.min(h) >= 130.0 {
                        self.brackets(x + 5.0, y + 5.0, w - 10.0, h - 10.0, 7.0, t.red.alpha(0.34));
                    }
                }
            }
        }
    }

    fn brackets(&mut self, x: f32, y: f32, w: f32, h: f32, len: f32, c: C) {
        for (bx, dx) in [(x, 1.0), (x + w - 1.0, -1.0)] {
            for (by, dy) in [(y, 1.0), (y + h - 1.0, -1.0)] {
                let hx = if dx > 0.0 { bx } else { bx + 1.0 - len };
                let vy = if dy > 0.0 { by } else { by + 1.0 - len };
                self.rect(hx, by, len, 1.0, c);
                self.rect(bx, vy, 1.0, len, c);
            }
        }
    }
}

// ---- banner ----------------------------------------------------------------------------------------------------------------------

fn banner() -> String {
    let l = look(Kind::Modern, "noir", false);
    let t = l.theme;
    let (w, h) = (1280.0, 440.0);
    let mut s = Svg::new(w, h);
    s.rect(0.0, 0.0, w, h, t.bg);
    // a field of faint dots, the paper the wordmark is printed on
    s.defs.push_str(&format!(
        "<pattern id=\"grid\" width=\"16\" height=\"16\" patternUnits=\"userSpaceOnUse\"><rect x=\"0\" y=\"0\" width=\"1\" height=\"1\"{}/></pattern>\n",
        paint("fill", t.text.alpha(0.10))
    ));
    s.raw("<rect width=\"1280\" height=\"440\" fill=\"url(#grid)\"/>");
    s.pxbox(24.0, 24.0, w - 48.0, h - 48.0, t.panel.alpha(0.55), t.border, 6.0, &l, false);

    // the wordmark: lit dots go into a mask, so one band of accent can run across them
    let (x0, y0, pitch, r) = (84.0, 92.0, 17.0, 5.9);
    let word = "EVEVOID";
    let cells = text_cells(word);
    let cols = word.chars().count() * 6 - 1;
    for row in 0..7 {
        for col in 0..cols {
            if !cells.contains(&(col, row)) {
                s.circle(x0 + col as f32 * pitch + r, y0 + row as f32 * pitch + r, r * 0.34, t.text.alpha(0.09));
            }
        }
    }
    let mut mask = String::from("<mask id=\"lit\" maskUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"1280\" height=\"440\"><g fill=\"#fff\">");
    for (cx, cy) in &cells {
        let _ = write!(mask, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>", n(x0 + *cx as f32 * pitch + r), n(y0 + *cy as f32 * pitch + r), n(r));
    }
    mask.push_str("</g></mask>\n");
    s.defs.push_str(&mask);
    s.defs.push_str(&format!(
        "<linearGradient id=\"band\" x1=\"0\" x2=\"1\" y1=\"0\" y2=\"0\"><stop offset=\"0\" stop-color=\"{a}\" stop-opacity=\"0\"/><stop offset=\".5\" stop-color=\"{a}\"/><stop offset=\"1\" stop-color=\"{a}\" stop-opacity=\"0\"/></linearGradient>\n",
        a = t.red.hex_str()
    ));
    s.raw("<g mask=\"url(#lit)\">");
    s.rect(0.0, 0.0, w, h, t.text);
    s.raw("<rect class=\"sweep\" x=\"0\" y=\"80\" width=\"260\" height=\"140\" fill=\"url(#band)\"/>");
    s.raw("</g>");
    let end = x0 + cols as f32 * pitch + r * 2.0;
    s.rect(end + 18.0, y0, 14.0, 14.0, t.red);
    s.rect_class(end + 18.0, y0, 14.0, 14.0, t.red.alpha(0.0), "pulse", 0.0);

    // under it
    let by = y0 + 7.0 * pitch + 40.0;
    s.mono(x0, by, "E V E   O N L I N E ,   N A T I V E .", t.text_dim, 15.0);
    s.text(
        x0,
        by + 32.0,
        "Market, industry, intel, war, fit and route desks in one Rust binary, drawn on the GPU in xcyOS's own look.",
        t.text_faint,
        15.0,
        SANS,
        "",
    );
    // chips
    let chips = ["VOID LINUX", "WAYLAND", "VULKAN", "RUST 2024", "ZEN 4 / ZEN 5", "xcyOS"];
    let mut cx = x0;
    let cy = by + 62.0;
    for chip in chips {
        let cw = chip.chars().count() as f32 * 8.4 + 24.0;
        s.pxbox(cx, cy, cw, 26.0, t.surface, t.border.lerp(t.red, 0.45), 0.0, &l, false);
        s.mono(cx + 12.0, cy + 17.5, chip, t.accent_text(), 12.0);
        cx += cw + 10.0;
    }

    // the readout on the right: what this build is, in the terminal's own manner
    let (px, py, pw, ph) = (840.0, 56.0, 380.0, 328.0);
    let tl = look(Kind::Terminal, "noir", false);
    s.pxbox(px, py, pw, ph, t.code_bg, t.border, 0.0, &tl, false);
    s.rect(px + 14.0, py + 14.0, 6.0, 6.0, t.red);
    s.mono(px + 30.0, py + 21.0, "BUILD", t.text, 12.0);
    s.rect(px + 84.0, py + 17.0, pw - 98.0, 1.0, t.border);
    let rows = [
        ("target", "x86_64 · znver4 · znver5"),
        ("display", "wayland · xdg-shell"),
        ("gpu", "vulkan · wgpu 30"),
        ("ui", "egui 0.38 · whole pixels"),
        ("look", "3 styles × 15 themes × 2"),
        ("modules", "39 · 1,688 commands"),
        ("init", "runit"),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = py + 56.0 + i as f32 * 26.0;
        s.mono(px + 18.0, y, &format!("{k:<8}::"), t.text_faint, 13.0);
        s.mono(px + 106.0, y, v, t.text, 13.0);
    }
    // a frame-time meter in cells, lit one after the other
    let my = py + ph - 62.0;
    s.mono(px + 18.0, my, "frame", t.text_faint, 12.0);
    for i in 0..28 {
        let lit = i < 9;
        let c = if lit { t.red } else { t.border };
        s.rect_class(px + 76.0 + i as f32 * 10.0, my - 11.0, 6.0, 14.0, c, if lit { "scan" } else { "" }, i as f32 * 0.09);
    }
    s.mono(px + 18.0, py + ph - 24.0, "$", t.red, 13.0);
    s.mono(px + 32.0, py + ph - 24.0, "evevoid", t.text, 13.0);
    s.raw(&format!("<rect class=\"blink\" x=\"{}\" y=\"{}\" width=\"8\" height=\"15\"{}/>", n(px + 100.0), n(py + ph - 36.0), paint("fill", t.text)));
    s.finish("evevoid", "evevoid: EVE Online as a native Rust app for Void Linux and xcyOS, on Wayland and Vulkan. Dot-matrix wordmark with an accent band sweeping across it, and a terminal-style build readout.")
}

// ---- the three styles ------------------------------------------------------------------------------------------------------------

/// one panel of the Look page, drawn in the style of `l`
fn plate(s: &mut Svg, x: f32, y: f32, w: f32, h: f32, l: &Look) {
    let t = l.theme;
    let kind = l.style.kind;
    let pixel = kind == Kind::Pixel;
    s.pxbox(
        x,
        y,
        w,
        h,
        t.panel,
        t.border,
        if pixel {
            3.0
        } else if kind == Kind::Modern {
            6.0
        } else {
            0.0
        },
        l,
        true,
    );
    let pad = 20.0;
    // section header
    let hy = y + 28.0;
    let label = match kind {
        Kind::Modern => "STYLE",
        Kind::Terminal => "-- style",
        Kind::Pixel => "STYLE",
    };
    if kind != Kind::Terminal {
        s.rect(x + pad, hy - 8.0, 6.0, 6.0, t.red);
    }
    let lx = x + pad + if kind == Kind::Terminal { 0.0 } else { 16.0 };
    let lw = match kind {
        Kind::Pixel => {
            s.pixel_text(lx, hy - 9.0, label, PX, t.text);
            text_width(label, PX)
        }
        Kind::Terminal => {
            s.mono(lx, hy, label, t.text_dim, 12.0);
            8.0 * 7.2
        }
        Kind::Modern => {
            s.text(lx, hy, label, t.text, 11.0, MONO, "letter-spacing=\"2.4\"");
            5.0 * 9.4
        }
    };
    s.rect(lx + lw + 12.0, hy - 5.0, x + w - pad - lx - lw - 12.0, 1.0, t.border);

    // a gauge
    let gy = y + 58.0;
    let gw = w - 2.0 * pad;
    match kind {
        Kind::Modern => {
            s.rect(x + pad, gy, gw, 4.0, t.surface);
            s.rect(x + pad, gy, gw * 0.62, 4.0, t.red);
        }
        Kind::Terminal => {
            let cells = (gw / 8.0) as i32;
            for i in 0..cells {
                let c = if (i as f32) < cells as f32 * 0.62 { t.red } else { t.border };
                s.rect(x + pad + i as f32 * 8.0, gy - 5.0, 5.0, 14.0, c);
            }
        }
        Kind::Pixel => {
            let cells = 12;
            let cw = gw / cells as f32;
            for i in 0..cells {
                let lit = (i as f32) < cells as f32 * 0.62;
                let c = if lit { t.red } else { t.surface };
                s.rect(x + pad + i as f32 * cw, gy - 4.0, cw - 3.0, 12.0, c);
                if lit {
                    s.rect(x + pad + i as f32 * cw, gy - 4.0, cw - 3.0, PX, c.lerp(C(0xffffffff), 0.3));
                }
            }
        }
    }

    // buttons
    let by = y + 86.0;
    let ok_w = 64.0;
    s.pxbox(x + pad, by, ok_w, 30.0, t.red, if pixel { t.red.lerp(C(0xff000000), 0.4) } else { t.red }, if pixel { 2.0 } else { 0.0 }, l, true);
    ctext(s, kind, x + pad + ok_w / 2.0, by + 20.0, "OK", t.on_accent);
    s.pxbox(x + pad + ok_w + 12.0, by, 96.0, 30.0, t.surface, t.border, 0.0, l, true);
    ctext(s, kind, x + pad + ok_w + 12.0 + 48.0, by + 20.0, "CANCEL", t.text);

    // a switch, the way the style draws one
    let ty = y + 140.0;
    match kind {
        Kind::Modern => {
            s.frame(x + pad, ty, 34.0, 16.0, t.red, 1.0);
            s.rect(x + pad + 2.0, ty + 2.0, 30.0, 12.0, t.red.alpha(0.22));
            s.rect(x + pad + 20.0, ty + 3.0, 11.0, 10.0, t.red);
            s.text(x + pad + 46.0, ty + 13.0, "animations", t.text, 13.0, SANS, "");
        }
        Kind::Terminal => {
            s.mono(x + pad, ty + 13.0, "[x]", t.red, 13.0);
            s.mono(x + pad + 34.0, ty + 13.0, "animations", t.text, 13.0);
        }
        Kind::Pixel => {
            s.notched(x + pad, ty, 18.0, 18.0, 4.0, t.border);
            s.notched(x + pad + 2.0, ty + 2.0, 14.0, 14.0, 2.0, t.surface);
            s.rect(x + pad + 5.0, ty + 5.0, 8.0, 8.0, t.red);
            s.pixel_text(x + pad + 30.0, ty + 2.0, "ANIMATIONS", PX, t.text);
        }
    }

    // a list with a selected row
    let rows = [("noir", PRESETS[0].pal.accent), ("phosphor", PRESETS[1].pal.accent), ("amber", PRESETS[2].pal.accent)];
    for (i, (name, acc)) in rows.iter().enumerate() {
        let ry = y + 176.0 + i as f32 * 34.0;
        let sel = i == 0;
        let rw = w - 2.0 * pad;
        match (kind, sel) {
            (Kind::Modern, true) => {
                s.rect(x + pad, ry, rw, 28.0, t.red.alpha(0.12));
                s.rect(x + pad, ry, 2.0, 28.0, t.red);
            }
            (Kind::Terminal, true) => s.rect(x + pad, ry, rw, 28.0, t.red),
            (Kind::Pixel, true) => {
                s.notched(x + pad + 3.0, ry + 3.0, rw, 28.0, 4.0, t.shade);
                s.notched(x + pad, ry, rw, 28.0, 4.0, t.red.lerp(t.panel, 0.55));
                s.notched(x + pad + 2.0, ry + 2.0, rw - 4.0, 24.0, 2.0, t.red.lerp(t.panel, 0.7));
            }
            _ => s.frame(x + pad, ry, rw, 28.0, t.border, 1.0),
        }
        let ink = if kind == Kind::Terminal && sel {
            t.on_accent
        } else if sel {
            t.text_hi
        } else {
            t.text_dim
        };
        let tx = x + pad + 12.0;
        match kind {
            Kind::Pixel => s.pixel_text(tx, ry + 7.0, name, PX, ink),
            Kind::Terminal => s.mono(tx, ry + 18.0, name, ink, 13.0),
            Kind::Modern => s.text(tx, ry + 18.0, name, ink, 13.0, SANS, ""),
        }
        for k in 0..3 {
            let c = C::hex(*acc).lerp(t.bg, 0.0 + 0.32 * k as f32);
            s.rect(x + w - pad - 12.0 - 3.0 * 14.0 + k as f32 * 14.0, ry + 9.0, 10.0, 10.0, c);
        }
    }
}

/// centred text of the style's own sort
fn ctext(s: &mut Svg, kind: Kind, cx: f32, base: f32, text: &str, c: C) {
    match kind {
        Kind::Pixel => {
            let w = text_width(text, PX);
            s.pixel_text(cx - w / 2.0, base - 13.0, text, PX, c);
        }
        Kind::Terminal => s.text(cx, base - 1.0, text, c, 12.0, MONO, "text-anchor=\"middle\""),
        Kind::Modern => s.text(cx, base - 1.0, text, c, 11.0, MONO, "text-anchor=\"middle\" letter-spacing=\"1.6\""),
    }
}

fn styles() -> String {
    let (w, h) = (1280.0, 486.0);
    let base = look(Kind::Modern, "noir", false);
    let t = base.theme;
    let mut s = Svg::new(w, h);
    s.rect(0.0, 0.0, w, h, t.bg);
    s.mono(32.0, 44.0, "THREE STYLES · ONE CODEBASE · EVERY THEME IN EVERY STYLE", t.text_faint, 12.0);
    s.rect(32.0, 56.0, w - 64.0, 1.0, t.border);
    for (i, kind) in Kind::ALL.into_iter().enumerate() {
        let l = look(kind, "noir", false);
        let x = 32.0 + i as f32 * 416.0;
        plate(&mut s, x, 82.0, 384.0, 306.0, &l);
        let cap = kind.id().to_uppercase();
        s.mono(x, 424.0, &cap, t.accent_text(), 14.0);
        s.mono(x, 446.0, kind.about(), t.text_dim, 12.0);
        s.mono(x, 466.0, &format!("font · {}", kind.font()), t.text_faint, 11.0);
    }
    s.finish("The three styles", "The same panel drawn in the modern, terminal and pixel styles of xcyOS: fine lines and corner marks, mono frames and [x] boxes, stepped corners and hard cells.")
}

// ---- the fifteen themes -----------------------------------------------------------------------------------------------------------

fn mini(s: &mut Svg, x: f32, y: f32, w: f32, h: f32, t: &Theme) {
    s.rect(x, y, w, h, t.bg);
    let (px, py) = (x + 8.0, y + 8.0);
    let (pw, ph) = (w - 16.0, h - 16.0);
    s.rect(px, py, pw, ph, t.panel);
    s.frame(px, py, pw, ph, t.border, 1.0);
    s.rect(px, py, pw, 1.0, t.red.alpha(0.8));
    s.rect(px + 9.0, py + 11.0, 5.0, 5.0, t.red);
    s.rect(px + 20.0, py + 12.0, pw * 0.34, 3.0, t.text);
    s.rect(px + 9.0, py + 26.0, pw * 0.7, 2.0, t.text_dim);
    s.rect(px + 9.0, py + 34.0, pw * 0.5, 2.0, t.text_faint);
    // cells
    let cells = 9;
    let cw = (pw - 18.0) / cells as f32;
    for i in 0..cells {
        s.rect(px + 9.0 + i as f32 * cw, py + 46.0, cw - 2.0, 6.0, if i < 6 { t.red } else { t.border });
    }
    // the second colour, a warning, a good
    for (i, c) in [t.two, t.warn, t.ok, t.err].into_iter().enumerate() {
        s.rect(px + 9.0 + i as f32 * 14.0, py + ph - 17.0, 10.0, 8.0, c);
    }
    s.rect(px + pw - 38.0, py + ph - 19.0, 29.0, 11.0, t.red);
    s.rect(px + pw - 33.0, py + ph - 15.0, 19.0, 2.0, t.on_accent);
}

fn themes() -> String {
    let (w, h) = (1280.0, 650.0);
    let base = look(Kind::Modern, "noir", false);
    let t0 = base.theme;
    let mut s = Svg::new(w, h);
    s.rect(0.0, 0.0, w, h, C::hex(0x050506));
    s.mono(32.0, 44.0, "FIFTEEN THEMES · EACH DARK AND LIGHT · ONE ACCENT DRIVES EVERY SHADE", t0.text_faint, 12.0);
    s.rect(32.0, 56.0, w - 64.0, 1.0, t0.border);
    let (cw, ch, gx, gy) = (232.0, 156.0, 16.0, 32.0);
    for (i, p) in PRESETS.iter().enumerate() {
        let (col, row) = (i % 5, i / 5);
        let x = 32.0 + col as f32 * (cw + gx);
        let y = 80.0 + row as f32 * (ch + gy);
        let dark = look(Kind::Modern, p.id, false).theme;
        let light = look(Kind::Modern, p.id, true).theme;
        mini(&mut s, x, y, cw / 2.0, ch, &dark);
        mini(&mut s, x + cw / 2.0, y, cw / 2.0, ch, &light);
        s.frame(x, y, cw, ch, dark.border, 1.0);
        s.rect(x + cw / 2.0, y, 1.0, ch, dark.border);
        s.mono(x, y + ch + 18.0, p.id, dark.text_dim, 12.0);
        // the five numbers a palette is made of
        let pal = [p.pal.bg, p.pal.ink, p.pal.accent, p.pal.second, p.pal.alert];
        for (k, c) in pal.iter().enumerate() {
            s.rect(x + cw - 5.0 * 12.0 + k as f32 * 12.0, y + ch + 9.0, 10.0, 10.0, C::hex(*c));
            s.frame(x + cw - 5.0 * 12.0 + k as f32 * 12.0, y + ch + 9.0, 10.0, 10.0, C::hex(0x2a2a30), 1.0);
        }
    }
    s.finish("The fifteen themes", "Fifteen themes, each shown dark on the left and light on the right: noir, phosphor, amber, ice, violet, ember, mono, acid, neon, sakura, blood, arctic, moss, midnight and abyss.")
}

// ---- what it runs on ---------------------------------------------------------------------------------------------------------------

fn chip(s: &mut Svg, x: f32, y: f32, w: f32, h: f32, label: &str, sub: &str, l: &Look, hot: bool) {
    let t = l.theme;
    let line = if hot { t.red } else { t.border };
    s.pxbox(x, y, w, h, t.panel, line, 0.0, l, false);
    s.mono(x + 14.0, y + 24.0, label, if hot { t.accent_text() } else { t.text }, 14.0);
    s.mono(x + 14.0, y + 44.0, sub, t.text_faint, 11.0);
}

fn scope() -> String {
    let l = look(Kind::Terminal, "noir", false);
    let t = l.theme;
    let (w, h) = (1280.0, 300.0);
    let mut s = Svg::new(w, h);
    s.rect(0.0, 0.0, w, h, t.bg);
    s.mono(32.0, 40.0, "THE WHOLE STACK, TOP TO BOTTOM · NOTHING ELSE IS BUILT, TESTED OR SUPPORTED", t.text_faint, 12.0);
    s.rect(32.0, 52.0, w - 64.0, 1.0, t.border);
    s.defs.push_str(&format!("<marker id=\"ar\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto\"><path d=\"M0 0L8 4L0 8Z\" fill=\"{}\"/></marker>\n", t.red.hex_str()));
    let items = [
        ("VOID LINUX", "glibc · runit", false),
        ("xcyOS", "oxcyde · xcywm", true),
        ("WAYLAND", "xdg-shell · wl_seat", false),
        ("winit 0.30", "wayland only", false),
        ("egui 0.38", "whole-pixel skin", true),
        ("wgpu 30", "vulkan only", false),
        ("YOUR GPU", "zen 4 / zen 5 host", false),
    ];
    let cw = 148.0;
    let gap = (w - 64.0 - 7.0 * cw) / 6.0;
    for (i, (a, b, hot)) in items.iter().enumerate() {
        let x = 32.0 + i as f32 * (cw + gap);
        chip(&mut s, x, 92.0, cw, 62.0, a, b, &l, *hot);
        if i < 6 {
            s.line(x + cw + 3.0, 123.0, x + cw + gap - 4.0, 123.0, t.red, 1.5, "class=\"flow\" marker-end=\"url(#ar)\"");
        }
    }
    // the three things the gate checks, as cells
    let checks = [
        ("DEPENDENCY TREE", "no other display, GL or OS crate"),
        ("SOURCES", "wayland loop · vulkan backend · needs a compositor"),
        ("BINARY", "links libc and nothing else at load time"),
    ];
    for (i, (a, b)) in checks.iter().enumerate() {
        let x = 32.0 + i as f32 * 414.0;
        s.pxbox(x, 190.0, 394.0, 74.0, t.code_bg, t.border, 0.0, &l, false);
        s.mono(x + 14.0, 216.0, &format!("[x] {a}"), t.text, 13.0);
        s.mono(x + 14.0, 240.0, b, t.text_faint, 11.0);
    }
    s.mono(32.0, 288.0, "cargo xtask scope", t.red, 12.0);
    s.mono(172.0, 288.0, "runs these three in every local gate; a break stops the push", t.text_faint, 12.0);
    s.finish(
        "What evevoid runs on",
        "The stack from Void Linux and xcyOS through Wayland, winit, egui, wgpu and Vulkan to the GPU, and the three checks of the scope gate.",
    )
}

// ---- architecture ------------------------------------------------------------------------------------------------------------------

fn node(s: &mut Svg, x: f32, y: f32, w: f32, h: f32, title: &str, lines: &[&str], l: &Look, kind: u8) {
    let t = l.theme;
    let (fill, line) = match kind {
        0 => (t.panel, t.border),
        1 => (t.code_bg, t.red.lerp(t.border, 0.35)),
        _ => (t.bg, t.border),
    };
    s.pxbox(x, y, w, h, fill, line, 0.0, l, false);
    s.rect(x + 12.0, y + 15.0, 6.0, 6.0, if kind == 1 { t.red } else { t.two });
    s.mono(x + 26.0, y + 22.0, title, t.text, 13.0);
    for (i, ln) in lines.iter().enumerate() {
        s.mono(x + 14.0, y + 44.0 + i as f32 * 17.0, ln, t.text_faint, 11.0);
    }
}

fn architecture(root: &Path) -> String {
    let l = look(Kind::Terminal, "noir", false);
    let t = l.theme;
    let c = Counts::read(root);
    let (w, h) = (1280.0, 780.0);
    let mut s = Svg::new(w, h);
    s.rect(0.0, 0.0, w, h, t.bg);
    s.mono(32.0, 40.0, "WORKSPACE · WHO TALKS TO WHOM · WHAT PROVES EACH PART", t.text_faint, 12.0);
    s.rect(32.0, 52.0, w - 64.0, 1.0, t.border);
    s.defs.push_str(&format!("<marker id=\"ar\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0 0L8 4L0 8Z\" fill=\"{}\"/></marker>\n", t.red.hex_str()));
    let flow = |s: &mut Svg, d: &str| s.path(d, None, Some((t.red, 1.4)), "class=\"flow\" marker-end=\"url(#ar)\"");

    // four rows: what is true on the left, the pure crates in the middle
    let rows = [76.0_f32, 170.0, 264.0, 358.0, 452.0, 546.0];
    node(&mut s, 32.0, rows[0], 262.0, 76.0, "xcywm-px", &["theme.rs + style.rs", "compiled unchanged"], &l, 2);
    node(&mut s, 32.0, rows[1], 262.0, 76.0, "eve  modules.ts", &["src/lib/modules.ts", "executed under node"], &l, 2);
    node(&mut s, 32.0, rows[2], 262.0, 76.0, "eve  market.ts + depth.ts", &["fees, books, the depth walk", "executed under node"], &l, 2);
    node(&mut s, 32.0, rows[3], 262.0, 76.0, "style.json", &["~/.config/xcywm", "read, never written"], &l, 2);
    node(&mut s, 32.0, rows[4], 262.0, 76.0, "xcysh  integrations.rs", &["manifest loader, bar-line parser", "compiled unchanged"], &l, 2);
    node(&mut s, 400.0, rows[0], 250.0, 76.0, "evo-theme", &["palettes · themes · looks", "pure: no window, no file"], &l, 0);
    node(&mut s, 400.0, rows[1], 250.0, 76.0, "evo-core", &["39 modules · command grammar", "pure: no window, no file"], &l, 0);
    node(&mut s, 400.0, rows[2], 250.0, 76.0, "evo-market", &["fees · order book · depth walk", "pure: no window, no file"], &l, 0);
    node(&mut s, 400.0, rows[3], 250.0, 76.0, "evo-xcy", &["xdg paths · look files", "inotify, zero idle cost"], &l, 0);
    node(&mut s, 400.0, rows[4], 250.0, 76.0, "evo-hooks", &["launcher · bar · tray · cards", "one instance · links · IPC"], &l, 0);
    node(&mut s, 32.0, rows[5], 262.0, 76.0, "eve  format.ts + type-search", &["numbers, pooling, the search", "executed under node"], &l, 2);
    node(&mut s, 400.0, rows[5], 250.0, 76.0, "evo-sde · esi · industry", &["game data · ESI · job maths", "intel · war · fits · routes"], &l, 0);
    node(&mut s, 750.0, rows[0], 220.0, 76.0, "evo-ui", &["whole-pixel canvas", "widgets in 3 styles"], &l, 0);
    node(&mut s, 1030.0, 170.0, 218.0, 240.0, "evevoid", &["window · command line", "home · look · modules", "xcyOS page · alerts", "wayland + vulkan"], &l, 1);
    // proofs under the crates
    s.mono(400.0, 666.0, &format!("{} theme cases · {} commands · {} paths", c.theme, c.commands, c.paths), t.text_dim, 12.0);
    s.mono(400.0, 686.0, &format!("{} market cases · {} number formats · {} type searches", c.market, c.format, c.search), t.text_dim, 12.0);
    s.mono(
        400.0,
        706.0,
        &format!(
            "{} shell actions · {} pictures · {} ESI tests · {} intel pastes · {} war boards · {} fits",
            c.shell_actions, c.pictures, c.esi_tests, c.intel_pastes, c.war_boards, c.fits
        ),
        t.text_dim,
        12.0,
    );
    s.mono(
        400.0,
        726.0,
        &format!("{} gate routes · {} jump chains · {} distances · {} stargates", c.gate_routes, c.jump_chains, c.distances, c.stargates),
        t.text_dim,
        12.0,
    );
    s.mono(400.0, 750.0, "each one replayed on every gate", t.text_faint, 11.0);
    s.mono(400.0, 768.0, "the ESI client is tried on a stand-in, never the live API", t.text_faint, 11.0);

    let cy = |y: f32| y + 38.0;
    for r in [rows[0], rows[1], rows[2], rows[3]] {
        flow(&mut s, &format!("M294 {} L400 {}", n(cy(r)), n(cy(r))));
    }
    flow(&mut s, &format!("M650 {} L750 {}", n(cy(rows[0])), n(cy(rows[0]))));
    flow(&mut s, &format!("M650 {} L690 {} L690 {} L650 {}", n(cy(rows[0]) + 36.0), n(cy(rows[0]) + 36.0), n(cy(rows[3]) - 12.0), n(cy(rows[3]) - 12.0)));
    flow(&mut s, &format!("M970 {} L1000 {} L1000 184 L1030 184", n(cy(rows[0])), n(cy(rows[0]))));
    flow(&mut s, &format!("M650 {} L1030 {}", n(cy(rows[1])), n(cy(rows[1]))));
    flow(&mut s, &format!("M650 {} L1030 {}", n(cy(rows[2])), n(cy(rows[2]))));
    flow(&mut s, &format!("M650 {} L1000 {} L1000 322 L1030 322", n(cy(rows[3])), n(cy(rows[3]))));
    flow(&mut s, &format!("M294 {} L400 {}", n(cy(rows[4])), n(cy(rows[4]))));
    flow(&mut s, &format!("M650 {} L1016 {} L1016 390 L1030 390", n(cy(rows[4])), n(cy(rows[4]))));
    flow(&mut s, &format!("M294 {} L400 {}", n(cy(rows[5])), n(cy(rows[5]))));
    // the data and the client join the hooks' line into evevoid
    s.path(&format!("M650 {} L1016 {} L1016 490", n(cy(rows[5])), n(cy(rows[5]))), None, Some((t.red, 1.4)), "class=\"flow\"");
    // the arrow from evevoid down to the compositor and the shell, and back: ipc, the bus
    s.line(1139.0, 410.0, 1139.0, 480.0, t.red, 1.4, "class=\"flow\" marker-end=\"url(#ar)\"");
    node(&mut s, 1030.0, 480.0, 218.0, 78.0, "xcywm + xcysh", &["compositor · shell", "ipc socket · session bus"], &l, 2);
    s.finish("Workspace", "The crates of evevoid and what feeds them: xcywm-px's theme code compiled unchanged, eve's module registry, market, industry, intel, war room, fitting and route maths, number formats and type search executed, xcysh's manifest loader and bar parser compiled unchanged, and oxcyde's style file read; evo-theme, evo-core, evo-market, evo-industry, evo-intel, evo-war, evo-fit, evo-route, evo-sde, evo-esi, evo-xcy and evo-hooks feed evo-ui and the evevoid app, which draws to xcywm and talks to xcysh.")
}

// ---- proof ---------------------------------------------------------------------------------------------------------------------------

fn count(path: &Path, needle: &str) -> usize {
    fs::read_to_string(path).map_or(0, |s| s.matches(needle).count())
}

/// Every number the pictures state, read from the repository so none of them can go stale.
struct Counts {
    theme: usize,
    commands: String,
    paths: usize,
    market: String,
    format: String,
    search: usize,
    types: String,
    shell_actions: usize,
    bar_lines: usize,
    pictures: usize,
    esi_tests: usize,
    industry: String,
    blueprints: String,
    jobs: usize,
    rigs: usize,
    intel_pastes: String,
    intel_rows: String,
    war_boards: usize,
    war_front: String,
    fits: String,
    fit_pastes: String,
    fit_names: String,
    fit_slots: String,
    gate_routes: String,
    jump_chains: String,
    distances: String,
    stargates: String,
    securities: String,
    constellations: String,
    systems: String,
    stations: String,
}

/// 29085 -> "29,085"
fn grouped(n: impl std::fmt::Display) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, ch) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

impl Counts {
    fn read(root: &Path) -> Counts {
        let theme = count(&root.join("crates/evo-theme/tests/fixtures/theme-oracle.json"), "\"case\":");
        let commands = count(&root.join("crates/evo-core/tests/fixtures/modules-oracle.json"), "{\"q\":") / 2;
        let paths = count(&root.join("crates/evo-core/tests/fixtures/modules-oracle.json"), "\"path\":");
        let pictures = fs::read_dir(root.join("crates/evevoid/tests/snapshots"))
            .map_or(0, |d| d.filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "png")).count());
        let json = |p: &str| fs::read_to_string(root.join(p)).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
        let market = fs::read_to_string(root.join("crates/evo-market/tests/fixtures/market-oracle.json"))
            .ok()
            .and_then(|j| j.split("\"caseTotal\":").nth(1).map(|r| r.chars().take_while(char::is_ascii_digit).collect::<String>()))
            .unwrap_or_default();
        // every case of every list in the format fixture, not its "source" line
        let format = json("crates/evo-core/tests/fixtures/format-oracle.json")
            .and_then(|v| v.as_object().map(|o| o.values().filter_map(|x| x.as_array()).map(Vec::len).sum::<usize>()))
            .unwrap_or(0);
        let sde = json("crates/evo-sde/tests/fixtures/sde-oracle.json");
        let search = sde.as_ref().and_then(|v| v["search"].as_array()).map_or(0, Vec::len);
        let types = sde.as_ref().and_then(|v| v["counts"]["types"].as_u64()).unwrap_or(0);
        // every case of every list in the industry fixture, and the whole jobs among them
        let industry_cases = json("crates/evo-industry/tests/fixtures/industry-oracle.json");
        let industry =
            industry_cases.as_ref().and_then(|v| v.as_object().map(|o| o.values().filter_map(|x| x.as_array()).map(Vec::len).sum::<usize>())).unwrap_or(0);
        let jobs = industry_cases.as_ref().and_then(|v| v["jobs"].as_array()).map_or(0, Vec::len);
        let built = json("crates/evo-sde/tests/fixtures/industry-oracle.json");
        let blueprints = built.as_ref().and_then(|v| v["counts"]["blueprints"].as_u64()).unwrap_or(0);
        let rigs = built.as_ref().and_then(|v| v["counts"]["rigs"].as_u64()).unwrap_or(0) as usize;
        // the pastes of the intel fixture, and every pilot, scan row and signature eve read out of them
        let intel = json("crates/evo-intel/tests/fixtures/intel-oracle.json");
        let cases = intel.as_ref().and_then(|v| v["cases"].as_array()).cloned().unwrap_or_default();
        let intel_rows: usize = cases.iter().map(|c| ["local", "dscan", "sigs"].iter().map(|k| c[*k].as_array().map_or(0, Vec::len)).sum::<usize>()).sum();
        let systems = sde.as_ref().and_then(|v| v["counts"]["systems"].as_u64()).unwrap_or(0);
        let stations = sde.as_ref().and_then(|v| v["counts"]["stations"].as_u64()).unwrap_or(0);
        let hooks = fs::read_to_string(root.join("crates/evo-hooks/tests/fixtures/shell-oracle.json")).unwrap_or_default();
        let esi_tests = ["src/date.rs", "src/model.rs", "src/client.rs", "src/net.rs", "tests/client.rs"]
            .iter()
            .map(|f| count(&root.join("crates/evo-esi").join(f), "#[test]"))
            .sum();
        let intel_pastes = cases.len();
        // the war room's boards eve's own `fwBoard` drew, the front-line rows among them, and the securities its display was run on
        let war = json("crates/evo-war/tests/fixtures/war-oracle.json");
        let war_cases = war.as_ref().and_then(|v| v["cases"].as_array()).cloned().unwrap_or_default();
        let war_front: usize = war_cases.iter().map(|c| c["front"].as_array().map_or(0, Vec::len)).sum();
        let securities = war.as_ref().and_then(|v| v["sec"].as_array()).map_or(0, Vec::len);
        let constellations = sde.as_ref().and_then(|v| v["counts"]["constellations"].as_u64()).unwrap_or(0);
        // the fitting engine's oracle: whole ship analyses eve made, the pasted fits it read, the names it resolved, the slots it gave
        let fit = json("crates/evo-fit/tests/fixtures/fit-oracle.json");
        let fit_len = |k: &str| fit.as_ref().and_then(|v| v[k].as_array()).map_or(0, Vec::len);
        // the route planner's oracle: every gate path and jump chain eve planned (on the real map and on made-up ones), every distance
        let route = json("crates/evo-route/tests/fixtures/route-oracle.json");
        let route_len = |k: &str| route.as_ref().and_then(|v| v[k].as_array()).map_or(0, Vec::len);
        let route_stat = |k: &str| route.as_ref().and_then(|v| v["stats"][k].as_u64()).unwrap_or(0);
        let gate_routes = route_stat("gateReal") + route_stat("gateSmall");
        let jump_chains = route_stat("jumpReal") + route_stat("jumpSmall");
        let distances = route_len("dist") + route_len("hypot");
        let stargates = sde.as_ref().and_then(|v| v["counts"]["jumps"].as_u64()).unwrap_or(0);
        Counts {
            theme,
            commands: grouped(commands),
            paths,
            market: grouped(market),
            format: grouped(format),
            search,
            types: grouped(types),
            shell_actions: hooks.matches("\"from\":").count(),
            bar_lines: hooks.matches("\"line\":").count(),
            pictures,
            esi_tests,
            industry: grouped(industry),
            blueprints: grouped(blueprints),
            jobs,
            rigs,
            intel_pastes: grouped(intel_pastes),
            intel_rows: grouped(intel_rows),
            war_boards: war_cases.len(),
            war_front: grouped(war_front),
            fits: grouped(fit_len("analysis")),
            fit_pastes: grouped(fit_len("pastes")),
            fit_names: grouped(fit_len("byName")),
            fit_slots: grouped(fit_len("slots")),
            gate_routes: grouped(gate_routes),
            jump_chains: grouped(jump_chains),
            distances: grouped(distances),
            stargates: grouped(stargates),
            securities: grouped(securities),
            constellations: grouped(constellations),
            systems: grouped(systems),
            stations: grouped(stations),
        }
    }
}

fn proof(root: &Path) -> String {
    let l = look(Kind::Modern, "noir", false);
    let t = l.theme;
    let c = Counts::read(root);
    let (w, h) = (1280.0, 1604.0);
    let mut s = Svg::new(w, h);
    s.rect(0.0, 0.0, w, h, t.bg);
    let stats = [
        (c.theme.to_string(), "THEME CASES", "equal to xcysh's own code"),
        (c.commands.clone(), "COMMANDS", "resolve like eve does"),
        (c.paths.to_string(), "PATHS", "land where eve's land"),
        (c.market.clone(), "MARKET CASES", "bit for bit with eve's maths"),
        (c.industry.clone(), "INDUSTRY CASES", "bit for bit with eve's job maths"),
        (c.format.clone(), "NUMBER FORMATS", "print like eve prints them"),
        (c.search.to_string(), "TYPE SEARCHES", "find what eve's search finds"),
        (c.types.clone(), "GAME TYPES", "baked in, counted against eve's data"),
        (c.blueprints.clone(), "BLUEPRINTS", "baked in, each with what it makes"),
        (c.jobs.to_string(), "WHOLE JOBS", "priced end to end like eve's page"),
        (c.rigs.to_string(), "RIGS", "with their reach, from the game's data"),
        (c.systems.clone(), "SYSTEMS", "baked in, each with its security"),
        (c.stations.clone(), "STATIONS", "baked in, with their systems"),
        (c.intel_pastes.clone(), "INTEL PASTES", "read like eve's parsers read them"),
        (c.intel_rows.clone(), "PILOTS AND SCAN ROWS", "that eve read out of those pastes"),
        (c.war_boards.to_string(), "WAR BOARDS", "drawn like eve's own fwBoard draws them"),
        (c.war_front.clone(), "FRONT-LINE ROWS", "in those boards, each one compared"),
        (c.securities.clone(), "SECURITIES", "shown, banded and coloured like eve's"),
        (c.constellations.clone(), "CONSTELLATIONS", "baked in, each with its region"),
        (c.fits.clone(), "WHOLE FITS", "analysed like eve's fitting engine does"),
        (c.fit_pastes.clone(), "EFT PASTES", "read like eve's fit parser reads them"),
        (c.fit_names.clone(), "FIT NAMES", "resolved to the same ship or module"),
        (c.fit_slots.clone(), "MODULE SLOTS", "the slot eve gives each module"),
        (c.gate_routes.clone(), "GATE ROUTES", "planned like eve's route planner plans them"),
        (c.jump_chains.clone(), "JUMP CHAINS", "cyno legs, fuel and fatigue like eve's"),
        (c.distances.clone(), "DISTANCES", "equal to eve's to the last bit"),
        (c.stargates.clone(), "STARGATES", "baked in, each with the places it joins"),
        (c.esi_tests.to_string(), "ESI TESTS", "against a stand-in, not the live API"),
        (c.shell_actions.to_string(), "SHELL ACTIONS", "loaded by xcysh's own loader"),
        (c.bar_lines.to_string(), "BAR LINES", "parsed by xcysh's own parser"),
        (c.pictures.to_string(), "PICTURES", "3 styles x 15 themes, and the desks"),
        ("0".to_string(), "OTHER BACKENDS", "in the dependency tree"),
    ];
    let cw = (w - 64.0 - 3.0 * 12.0) / 4.0;
    for (i, (num, a, b)) in stats.iter().enumerate() {
        let x = 32.0 + (i % 4) as f32 * (cw + 12.0);
        let y = 24.0 + (i / 4) as f32 * 196.0;
        s.pxbox(x, y, cw, 184.0, t.panel, t.border, 3.0, &l, false);
        // dots, not squares
        for (cx, cy) in text_cells(num) {
            s.circle(x + 20.0 + cx as f32 * 6.6 + 2.4, y + 28.0 + cy as f32 * 6.6 + 2.4, 2.4, t.text);
        }
        s.rect(x + 18.0, y + 106.0, cw - 36.0, 1.0, t.border);
        s.text(x + 18.0, y + 132.0, a, t.accent_text(), 10.0, MONO, "letter-spacing=\"1.5\"");
        s.text(x + 18.0, y + 154.0, b, t.text_faint, 11.0, SANS, "");
    }
    s.finish("What is checked", "Counts read from the repository: theme cases, commands, module paths, market and industry cases, whole jobs, number formats, type searches, pasted intel, faction-warfare boards, whole ship fits and pasted fits, gate routes, jump chains and distances against eve's own code, the game types, blueprints, rigs, constellations, systems, stations and stargates baked in, the tests of the ESI client (which runs against a stand-in), launcher actions and bar lines that xcysh's own code accepted, the golden pictures that tests replay, and zero other display or GPU backends in the dependency tree.")
}

// ---- Zen ----------------------------------------------------------------------------------------------------------------------------

fn zen() -> String {
    let l = look(Kind::Terminal, "noir", false);
    let t = l.theme;
    let (w, h) = (1280.0, 320.0);
    let mut s = Svg::new(w, h);
    s.rect(0.0, 0.0, w, h, t.bg);
    s.mono(32.0, 40.0, "ONE SOURCE, THREE BUILDS · A BUILD SHIPS ONLY IF IT WINS ON REAL HARDWARE", t.text_faint, 12.0);
    s.rect(32.0, 52.0, w - 64.0, 1.0, t.border);
    s.defs.push_str(&format!("<marker id=\"ar\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0 0L8 4L0 8Z\" fill=\"{}\"/></marker>\n", t.red.hex_str()));
    node(&mut s, 32.0, 100.0, 190.0, 84.0, "one source", &["cargo build --release", "lto fat · 1 codegen unit"], &l, 0);
    let flavours = [("x86-64-v3", "the control", false), ("znver4", "Zen 4: AVX-512", true), ("znver5", "Zen 5: full-width AVX-512", true)];
    for (i, (a, b, hot)) in flavours.iter().enumerate() {
        let y = 76.0 + i as f32 * 70.0;
        s.path(&format!("M222 142 L270 142 L270 {} L330 {}", n(y + 28.0), n(y + 28.0)), None, Some((t.red, 1.4)), "class=\"flow\" marker-end=\"url(#ar)\"");
        chip(&mut s, 330.0, y, 250.0, 56.0, a, b, &l, *hot);
        s.path(&format!("M580 {} L640 {} L640 142 L700 142", n(y + 28.0), n(y + 28.0)), None, Some((t.red, 1.4)), "class=\"flow\" marker-end=\"url(#ar)\"");
    }
    node(&mut s, 700.0, 100.0, 230.0, 84.0, "launcher", &["reads the CPU's flags", "runs the best that fits"], &l, 1);
    // the measuring bench: empty on purpose
    s.pxbox(990.0, 76.0, 258.0, 196.0, t.code_bg, t.border, 0.0, &l, false);
    s.rect(1004.0, 92.0, 6.0, 6.0, t.warn);
    s.mono(1018.0, 99.0, "BENCH", t.text, 12.0);
    s.mono(1004.0, 132.0, "frame time, p99", t.text_dim, 12.0);
    s.mono(1004.0, 154.0, "tessellate + text layout", t.text_dim, 12.0);
    s.mono(1004.0, 176.0, "depth walk, fit engine", t.text_dim, 12.0);
    for row in 0..3 {
        for i in 0..22 {
            s.rect_class(1004.0 + i as f32 * 10.4, 190.0 + row as f32 * 22.0, 6.0, 12.0, t.border, "scan", (i as f32 + row as f32 * 7.0) * 0.06);
        }
    }
    s.mono(1004.0, 262.0, "waiting for a Zen 4 / 5 machine", t.warn, 11.0);
    s.mono(32.0, 292.0, "No number is shown because none has been measured yet: that needs a Zen 4 or Zen 5 machine.", t.text_faint, 12.0);
    s.finish("Zen build flavours", "One source built three ways, x86-64-v3 as the control, znver4 and znver5; a launcher picks the best one the CPU runs. The benchmark panel is empty until measured on real Zen hardware.")
}

// ---- divider, logo --------------------------------------------------------------------------------------------------------------------

fn divider() -> String {
    let l = look(Kind::Modern, "noir", false);
    let t = l.theme;
    let (w, h) = (1280.0, 28.0);
    let mut s = Svg::new(w, h);
    // a wave wide enough to slide by one period
    let mut d = String::new();
    let period = 120.0;
    let mut x = -period;
    let mut first = true;
    while x <= w + period {
        let y = 14.0 + 6.0 * ((x / period) * std::f32::consts::TAU).sin() + 2.0 * ((x / period) * std::f32::consts::TAU * 3.0).sin();
        let _ = write!(d, "{}{} {}", if first { "M" } else { "L" }, n(x), n(y));
        first = false;
        x += 4.0;
    }
    s.raw("<g shape-rendering=\"geometricPrecision\"><g class=\"wave\">");
    s.path(&d, None, Some((t.red.alpha(0.55), 1.0)), "");
    s.raw("</g></g>");
    s.rect(0.0, 13.0, 40.0, 1.0, t.red);
    s.rect(w - 40.0, 13.0, 40.0, 1.0, t.red);
    s.rect(0.0, 10.0, 1.0, 7.0, t.red);
    s.rect(w - 1.0, 10.0, 1.0, 7.0, t.red);
    s.finish("", "a divider")
}

fn logo() -> String {
    let l = look(Kind::Pixel, "noir", false);
    let t = l.theme;
    let mut s = Svg::new(128.0, 128.0);
    let u = 4.0;
    s.notched(4.0 + 6.0, 4.0 + 6.0, 112.0, 112.0, 8.0, t.shade);
    s.notched(4.0, 4.0, 112.0, 112.0, 8.0, t.border);
    s.notched(8.0, 8.0, 104.0, 104.0, 4.0, t.bg);
    s.rect(16.0, 8.0, 88.0, 2.0, t.red.alpha(0.8));
    // a big E in dots, and the accent mark
    let cells = text_cells("E");
    for (cx, cy) in cells {
        s.rect(30.0 + cx as f32 * (u * 1.6), 30.0 + cy as f32 * (u * 1.6), u * 1.6 - 1.0, u * 1.6 - 1.0, t.text);
    }
    s.rect(88.0, 84.0, 12.0, 12.0, t.red);
    s.finish("evevoid", "the evevoid mark: a notched pixel tile with a pixel E and the accent square")
}

fn look_contract() -> String {
    let l = look(Kind::Terminal, "noir", false);
    let t = l.theme;
    let (w, h) = (1280.0, 300.0);
    let mut s = Svg::new(w, h);
    s.rect(0.0, 0.0, w, h, t.bg);
    s.mono(32.0, 40.0, "THE LOOK COMES FROM xcyOS · evevoid FOLLOWS IT, AND CAN KEEP ITS OWN", t.text_faint, 12.0);
    s.rect(32.0, 52.0, w - 64.0, 1.0, t.border);
    s.defs.push_str(&format!("<marker id=\"ar\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0 0L8 4L0 8Z\" fill=\"{}\"/></marker>\n", t.red.hex_str()));
    node(&mut s, 32.0, 84.0, 300.0, 90.0, "~/.config/xcywm/style.json", &["preset · palette · accent · light", "tint · lift · inner · colors"], &l, 2);
    node(&mut s, 32.0, 196.0, 300.0, 80.0, "XCYWM_STYLE", &["names another file for one run", "in place of style.json"], &l, 2);
    node(
        &mut s,
        470.0,
        120.0,
        300.0,
        108.0,
        "follow oxcyde",
        &["on: live changes arrive via inotify", "off: ~/.config/evevoid/look.json", "the Look page flips between them"],
        &l,
        1,
    );
    s.path("M332 129 L400 129 L400 160 L470 160", None, Some((t.red, 1.4)), "class=\"flow\" marker-end=\"url(#ar)\"");
    s.path("M332 233 L400 233 L400 190 L470 190", None, Some((t.red, 1.4)), "class=\"flow\" marker-end=\"url(#ar)\"");
    // the result: three styles x fifteen themes x two sides
    s.path("M770 174 L860 174", None, Some((t.red, 1.4)), "class=\"flow\" marker-end=\"url(#ar)\"");
    node(&mut s, 860.0, 84.0, 388.0, 186.0, "the look in force", &[], &l, 0);
    for (i, k) in Kind::ALL.iter().enumerate() {
        let y = 128.0 + i as f32 * 40.0;
        s.pxbox(884.0, y, 100.0, 28.0, t.surface, t.border, 0.0, &l, false);
        s.mono(896.0, y + 19.0, k.id(), t.text, 12.0);
    }
    for (i, p) in PRESETS.iter().enumerate() {
        let (col, row) = (i % 5, i / 5);
        s.rect(1012.0 + col as f32 * 44.0, 128.0 + row as f32 * 40.0, 38.0, 28.0, C::hex(p.pal.accent));
    }
    s.mono(884.0, 256.0, "× dark, light · tint, lift, inner", t.text_faint, 11.0);
    s.finish("Where the look comes from", "oxcyde's style file, or the XCYWM_STYLE override, feeds the follow-oxcyde switch; with it off evevoid uses its own look file. The result is one of three styles and fifteen themes, dark or light.")
}
