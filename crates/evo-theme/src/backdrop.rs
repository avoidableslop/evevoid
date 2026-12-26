//! The backdrop: the drift field of eve.xcy.cx, native. Sparse glyphs (`. · ' : ; + * x < > ◆`, mostly grey and one in sixteen the
//! accent) drift slowly on closed loops behind the panels, each at its own speed and each changing now and then into another glyph. The
//! panels are glass, so the field is seen through them.
//!
//! It is the web field's recipe (`src/fx/drift.tsx` of eve: the same glyph set and weights, the same speeds of up to 6 and 2.5 pixels a
//! second, the same count for a window, the same wrap-around, the same quieter alpha on inner pages), with the glyphs drawn in the face of
//! the style: a 3 × 5 pixel face that is two pixels large in modern, three in terminal and four in pixel, so a glyph is made of the same
//! rectangles the panels are. The home screen has the field at full strength and every other page at about half, as eve has.
//!
//! This is pure geometry: a list of rectangles on whole logical pixels, each with a tone of the theme and an alpha. The same function
//! draws the window, the preview tiles of the Look page, the pictures of the tests and the art of the README, and a test can count what
//! a frame costs. Nothing is brighter than [`MAX_ALPHA`], so text keeps the contrast the theme was built for. A frame is a function of a
//! whole number of ticks, so a frame costs the same however often the window is asked to draw it, and a still frame is just a tick.

use crate::look::Settings;
use crate::style::Kind;

/// no quad is more opaque than this (three quarters): a background is felt more than read
pub const MAX_ALPHA: u8 = 200;
/// the strength of the field on the home screen, and, as on eve's inner pages, on every other page (about half)
pub const HOME: f64 = 0.85;
pub const INNER: f64 = 0.55;
/// ticks a second. A glyph steps by a pixel of its own size at most three times a second, so ten is enough and cheap.
pub const FPS: f64 = 10.0;

/// whether the backdrop is drawn, and whether it moves
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    /// one frame that never changes: animations are off or motion is reduced
    Still,
    Live,
}

impl Mode {
    /// what the person asked for, and what oxcyde's settings allow: `lite` (the power-saving look) draws none, and motion that is off or
    /// reduced leaves a still frame
    pub fn resolve(on: bool, s: &Settings) -> Mode {
        if !on || s.lite {
            Mode::Off
        } else if !s.animations || s.reduce_motion {
            Mode::Still
        } else {
            Mode::Live
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Still => "still",
            Mode::Live => "live",
        }
    }
}

/// which colour of the theme a quad is drawn in
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// the quiet ink: the grey of the field
    Dim,
    /// the accent: eve's mint glyphs
    Accent,
}

/// a filled rectangle on whole logical pixels
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub tone: Tone,
    /// 1..=[`MAX_ALPHA`]
    pub a: u8,
}

/// how large a pixel of the face is in this style, in logical pixels
pub fn scale(kind: Kind) -> i32 {
    match kind {
        Kind::Modern => 2,
        Kind::Terminal => 3,
        Kind::Pixel => 4,
    }
}

/// the tick a moment falls in, with the person's animation speed
pub fn tick_at(secs: f64, speed: f32) -> u64 {
    (secs.max(0.0) * speed.clamp(0.1, 10.0) as f64 * FPS).floor() as u64
}

/// seconds until the next tick starts
pub fn next_in(secs: f64, speed: f32) -> f64 {
    let rate = speed.clamp(0.1, 10.0) as f64 * FPS;
    (tick_at(secs, speed) as f64 + 1.0) / rate - secs.max(0.0)
}

/// the moment a still backdrop shows (and a picture of a moving one is taken at)
pub const STILL_SECS: f64 = 20.0;

/// the frame a still backdrop shows
pub fn still_tick() -> u64 {
    (STILL_SECS * FPS) as u64
}

fn mix(x: u64) -> u64 {
    let mut x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn hash(a: u64, b: u64) -> u64 {
    mix(a ^ mix(b.wrapping_add(0x1234_5678)))
}

/// 0..1 from a hash
fn unit(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// the faces of the eleven glyphs, three pixels wide (the diamond five), five high: `#` is lit
pub const FACES: [[&str; 5]; 11] = [
    ["   ", "   ", "   ", "   ", " # "],           // .
    ["   ", "   ", " # ", "   ", "   "],           // ·
    [" # ", " # ", "   ", "   ", "   "],           // '
    ["   ", " # ", "   ", " # ", "   "],           // :
    ["   ", " # ", "   ", " # ", "#  "],           // ;
    ["   ", " # ", "###", " # ", "   "],           // +
    ["# #", " # ", "###", " # ", "# #"],           // *
    ["   ", "# #", " # ", "# #", "   "],           // x
    ["  #", " # ", "#  ", " # ", "  #"],           // <
    ["#  ", " # ", "  #", " # ", "#  "],           // >
    ["  #  ", " ### ", "#####", " ### ", "  #  "], // ◆
];

/// eve's `" ...··'':;+*x<>◆"`: a space (nothing), three dots, two middle dots, two apostrophes, one of each of the rest
pub const PICK: [Option<u8>; 16] =
    [None, Some(0), Some(0), Some(0), Some(1), Some(1), Some(2), Some(2), Some(3), Some(4), Some(5), Some(6), Some(7), Some(8), Some(9), Some(10)];

/// how many glyphs a window holds: eve's rule, one for every 420 pixels up to a cap that grows with the window (420 to 1100)
pub fn count(w: i32, h: i32) -> usize {
    let area = w.max(0) as f64 * h.max(0) as f64;
    let cap = (area / 4800.0).round().clamp(420.0, 1100.0) as usize;
    cap.min((area / 420.0).round() as usize)
}

/// the margin outside the window at which a glyph wraps to the other side
pub const WRAP: f64 = 12.0;

/// where glyph `i` is at time `t` (seconds) in a window of this size, before it is put on the grid: a closed loop at its own velocity
pub fn drift(i: u64, w: i32, h: i32, t: f64) -> (f64, f64) {
    let hi = hash(i, 0xD41F7);
    let (x0, y0) = (unit(hash(hi, 1)) * w as f64, unit(hash(hi, 2)) * h as f64);
    let (vx, vy) = (-6.0 + 12.0 * unit(hash(hi, 3)), -2.5 + 5.0 * unit(hash(hi, 4)));
    let (lw, lh) = (w as f64 + 2.0 * WRAP, h as f64 + 2.0 * WRAP);
    ((x0 + vx * t + WRAP).rem_euclid(lw) - WRAP, (y0 + vy * t + WRAP).rem_euclid(lh) - WRAP)
}

/// which face glyph `i` wears at time `t`: another one every twelve to forty seconds, each glyph at its own moment; `None` is a space
fn face_of(i: u64, t: f64) -> Option<u8> {
    let hi = hash(i, 0xD41F7);
    let (life, phase) = (12.0 + 28.0 * unit(hash(hi, 7)), 40.0 * unit(hash(hi, 8)));
    let epoch = ((t + phase) / life).floor() as u64;
    PICK[(hash(hi ^ 0xFACE, epoch) % 16) as usize]
}

struct Sink<'a> {
    out: &'a mut Vec<Quad>,
    w: i32,
    h: i32,
}

impl Sink<'_> {
    /// a rectangle cut to the window; nothing is pushed when nothing is left
    fn quad(&mut self, x: i32, y: i32, w: i32, h: i32, tone: Tone, a: u8) {
        let (x0, y0, x1, y1) = (x.max(0), y.max(0), (x + w).min(self.w), (y + h).min(self.h));
        if a == 0 || x1 <= x0 || y1 <= y0 {
            return;
        }
        self.out.push(Quad { x: x0 as f32, y: y0 as f32, w: (x1 - x0) as f32, h: (y1 - y0) as f32, tone, a: a.min(MAX_ALPHA) });
    }

    fn glyph(&mut self, x: i32, y: i32, face: usize, sc: i32, tone: Tone, a: u8) {
        for (gy, row) in FACES[face].iter().enumerate() {
            let b = row.as_bytes();
            let mut gx = 0;
            while gx < b.len() {
                if b[gx] != b'#' {
                    gx += 1;
                    continue;
                }
                let start = gx;
                while gx < b.len() && b[gx] == b'#' {
                    gx += 1;
                }
                self.quad(x + start as i32 * sc, y + gy as i32 * sc, (gx - start) as i32 * sc, sc, tone, a);
            }
        }
    }
}

/// the frame of a style at a tick, appended to `out` (which is emptied first) in logical pixels of a window of this size; `inner` is any
/// page but the home screen, where the field is quieter
pub fn scene(kind: Kind, width: f32, height: f32, tick: u64, inner: bool, out: &mut Vec<Quad>) {
    out.clear();
    let (w, h) = (width.clamp(1.0, 16384.0) as i32, height.clamp(1.0, 16384.0) as i32);
    let mut s = Sink { out, w, h };
    let (t, sc, weight) = (tick as f64 / FPS, scale(kind), if inner { INNER } else { HOME });
    for i in 0..count(w, h) as u64 {
        let Some(face) = face_of(i, t) else { continue };
        let hi = hash(i, 0xD41F7);
        let u = |k: u64| unit(hash(hi, k));
        let (x, y) = drift(i, w, h, t);
        // on the grid of the face, so a glyph is always the same shape however it is placed on the screen
        let (qx, qy) = ((x / sc as f64).floor() as i32 * sc, (y / sc as f64).floor() as i32 * sc);
        let tone = if u(6) < 0.06 { Tone::Accent } else { Tone::Dim };
        let a = ((0.25 + 0.65 * u(5)) * weight * 255.0) as u8;
        s.glyph(qx, qy, face as usize, sc, tone, a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 3] = [Kind::Modern, Kind::Terminal, Kind::Pixel];
    /// a size every grid divides: 2, 3 and 4
    const SIZES: [(f32, f32); 3] = [(1260.0, 840.0), (2520.0, 1260.0), (252.0, 168.0)];

    fn frame(kind: Kind, w: f32, h: f32, tick: u64) -> Vec<Quad> {
        let mut v = Vec::new();
        scene(kind, w, h, tick, false, &mut v);
        v
    }

    #[test]
    fn inner_pages_have_the_quieter_field_of_eves_inner_pages() {
        for k in KINDS {
            let (mut home, mut inner) = (Vec::new(), Vec::new());
            scene(k, 1260.0, 840.0, 300, false, &mut home);
            scene(k, 1260.0, 840.0, 300, true, &mut inner);
            assert_eq!(home.len(), inner.len(), "the same glyphs in the same places");
            let (hs, is) = (home.iter().map(|q| q.a as u32).sum::<u32>(), inner.iter().map(|q| q.a as u32).sum::<u32>());
            let ratio = is as f64 / hs as f64;
            assert!((ratio - INNER / HOME).abs() < 0.03, "{k:?}: {ratio} against {}", INNER / HOME);
            assert!(home.iter().map(|q| q.a).max() > inner.iter().map(|q| q.a).max());
            assert!(home.iter().all(|q| q.a <= MAX_ALPHA));
        }
    }

    #[test]
    fn the_mode_follows_the_person_and_oxcyde() {
        let s = Settings::default();
        assert_eq!(Mode::resolve(true, &s), Mode::Live);
        assert_eq!(Mode::resolve(false, &s), Mode::Off, "switched off");
        assert_eq!(Mode::resolve(true, &Settings { lite: true, ..s.clone() }), Mode::Off, "lite draws none");
        assert_eq!(Mode::resolve(true, &Settings { reduce_motion: true, ..s.clone() }), Mode::Still);
        assert_eq!(Mode::resolve(true, &Settings { animations: false, ..s.clone() }), Mode::Still);
        assert_eq!(Mode::resolve(false, &Settings { animations: false, ..s.clone() }), Mode::Off, "off wins over still");
        assert_eq!(Mode::resolve(true, &Settings { lite: true, reduce_motion: true, ..s }), Mode::Off, "lite wins over still");
    }

    #[test]
    fn ticks_follow_the_speed_and_the_next_one_is_never_late() {
        assert_eq!(tick_at(0.0, 1.0), 0);
        assert_eq!(tick_at(10.0, 1.0), 100);
        assert_eq!(tick_at(10.0, 2.0), 200, "twice the speed, twice the ticks");
        assert_eq!(tick_at(10.0, 0.0), 10, "the speed is kept between a tenth and ten");
        assert_eq!(tick_at(-3.0, 1.0), 0, "no time before the start");
        assert_eq!(still_tick(), 200);
        for secs in [0.0, 0.013, 1.999, 57.31] {
            let n = next_in(secs, 1.0);
            assert!(n > 0.0 && n <= 1.0 / FPS + 1e-9, "{secs}: {n}");
            assert_eq!(tick_at(secs + n + 1e-9, 1.0), tick_at(secs, 1.0) + 1, "the next tick is the next one");
        }
    }

    #[test]
    fn a_frame_is_a_function_of_the_tick() {
        for k in KINDS {
            for (w, h) in SIZES {
                assert_eq!(frame(k, w, h, 77), frame(k, w, h, 77), "{k:?}");
            }
        }
    }

    #[test]
    fn every_frame_is_quads_on_whole_pixels_inside_the_window_and_never_bright() {
        for k in KINDS {
            for (w, h) in SIZES {
                for tick in (0..4000).step_by(37) {
                    for q in frame(k, w, h, tick) {
                        for v in [q.x, q.y, q.w, q.h] {
                            assert_eq!(v, v.round(), "{k:?} {q:?}");
                        }
                        assert!(q.x >= 0.0 && q.y >= 0.0 && q.w >= 1.0 && q.h >= 1.0, "{k:?} {q:?}");
                        assert!(q.x + q.w <= w && q.y + q.h <= h, "{k:?} {q:?} in {w}x{h}");
                        assert!((1..=MAX_ALPHA).contains(&q.a), "{k:?} {q:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_glyph_is_always_the_same_shape_because_it_sits_on_the_grid_of_its_face() {
        for k in KINDS {
            let sc = scale(k) as f32;
            for tick in (0..3000).step_by(41) {
                for q in frame(k, 2520.0, 1260.0, tick) {
                    assert!([q.x, q.y, q.w, q.h].iter().all(|v| v % sc == 0.0), "{k:?} {q:?}: a pixel of the face is {sc} large");
                }
            }
        }
        assert_eq!(KINDS.map(scale), [2, 3, 4]);
    }

    #[test]
    fn a_window_holds_what_eves_field_holds() {
        // the rule of drift.tsx: min(cap, round(area / 420)), cap = min(1100, max(420, round(area / 4800)))
        assert_eq!(count(1920, 1080), 432);
        assert_eq!(count(1280, 720), 420);
        assert_eq!(count(3440, 1440), 1032);
        assert_eq!(count(8000, 4000), 1100);
        assert_eq!(count(100, 100), 24, "a tiny window is not crowded");
        assert_eq!(count(0, 0), 0);
    }

    #[test]
    fn the_glyphs_come_in_eves_proportions() {
        // " ...··'':;+*x<>◆": one space, three dots, two middle dots, two apostrophes, one each of the other eight
        let mut n = [0; 11];
        for p in PICK.iter().flatten() {
            n[*p as usize] += 1;
        }
        assert_eq!(PICK.iter().filter(|p| p.is_none()).count(), 1);
        assert_eq!(n, [3, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1]);
        // and a big window really wears all of them, and a space now and then
        let (mut seen, mut spaces, mut all) = ([false; 11], 0, 0);
        for tick in [0, 500, 1000] {
            for i in 0..count(2520, 1260) as u64 {
                all += 1;
                match face_of(i, tick as f64 / FPS) {
                    Some(f) => seen[f as usize] = true,
                    None => spaces += 1,
                }
            }
        }
        assert!(seen.iter().all(|s| *s), "every glyph appears: {seen:?}");
        let share = spaces as f64 / all as f64;
        assert!((0.03..0.10).contains(&share), "a sixteenth is nothing: {share}");
    }

    #[test]
    fn the_faces_are_eleven_different_shapes_of_three_by_five_and_the_diamond_five() {
        for (i, a) in FACES.iter().enumerate() {
            let width = if i == 10 { 5 } else { 3 };
            assert!(a.iter().all(|r| r.len() == width && r.chars().all(|c| c == '#' || c == ' ')), "face {i}");
            assert!(a.iter().any(|r| r.contains('#')), "face {i} is drawn");
            for b in &FACES[i + 1..] {
                assert_ne!(a, b, "face {i} repeats");
            }
        }
        let lit = |f: usize| FACES[f].iter().map(|r| r.matches('#').count()).sum::<usize>();
        assert_eq!((lit(0), lit(6), lit(10)), (1, 9, 13), "a dot is one pixel, a star nine, the diamond thirteen");
    }

    #[test]
    fn one_glyph_in_sixteen_is_the_accent() {
        let v = frame(Kind::Terminal, 2520.0, 1260.0, 400);
        let accent = v.iter().filter(|q| q.tone == Tone::Accent).count() as f64 / v.len() as f64;
        assert!((0.02..0.15).contains(&accent), "{accent}");
    }

    #[test]
    fn a_glyph_drifts_on_a_closed_loop_at_eves_speeds() {
        let (w, h) = (1260, 840);
        // how far out of the window a glyph goes before it wraps: eve's margin of 12 pixels, so none pops in or out inside the window
        let mut reach = (f64::MAX, f64::MIN);
        for i in 0..200u64 {
            let mut last = drift(i, w, h, 0.0);
            let (mut vx_max, mut vy_max) = (0.0f64, 0.0f64);
            let mut t = 0.0;
            while t < 900.0 {
                t += 0.5;
                let p = drift(i, w, h, t);
                (reach.0, reach.1) = (reach.0.min(p.0), reach.1.max(p.0));
                assert!(p.0 >= -12.0 && p.0 < w as f64 + 12.0 && p.1 >= -12.0 && p.1 < h as f64 + 12.0, "glyph {i} left the loop: {p:?}");
                let (dx, dy) = (p.0 - last.0, p.1 - last.1);
                // a wrap jumps to the other side; anything else is a step of at most 6 and 2.5 pixels a second
                if dx.abs() < 100.0 {
                    vx_max = vx_max.max(dx.abs() / 0.5);
                } else {
                    assert!(dx.abs() > w as f64 - 20.0, "{dx}");
                }
                if dy.abs() < 100.0 {
                    vy_max = vy_max.max(dy.abs() / 0.5);
                } else {
                    assert!(dy.abs() > h as f64 - 20.0, "{dy}");
                }
                last = p;
            }
            assert!(vx_max <= 6.0 + 1e-9 && vy_max <= 2.5 + 1e-9, "glyph {i}: {vx_max} {vy_max}");
        }
        assert!(reach.0 < -9.0 && reach.1 > w as f64 + 9.0, "the glyphs wrap in the margin outside the window, not inside it: {reach:?}");
        // and the field is not frozen: over a minute a glyph is somewhere else
        assert_ne!(drift(5, w, h, 0.0), drift(5, w, h, 60.0));
    }

    #[test]
    fn a_frame_is_cheap_even_on_a_big_window() {
        for k in KINDS {
            let (mut most, mut least) = (0, usize::MAX);
            for tick in 0..600 {
                let n = frame(k, 2560.0, 1440.0, tick).len();
                most = most.max(n);
                least = least.min(n);
            }
            assert!(most <= 4500, "{k:?}: {most} quads at 2560x1440");
            assert!(least >= 600, "{k:?}: {least}, the field is always there");
        }
    }

    #[test]
    fn the_cost_follows_the_area_and_not_more() {
        for k in KINDS {
            let small = (1..=20).map(|t| frame(k, 640.0, 360.0, t * 97).len()).sum::<usize>() as f64;
            let big = (1..=20).map(|t| frame(k, 2560.0, 1440.0, t * 97).len()).sum::<usize>() as f64;
            // sixteen times the pixels, but eve's floor of 420 glyphs and its cap: 420 against 768 of them
            assert!(big > small * 1.3 && big < small * 16.0, "{k:?}: {small} against {big}");
        }
    }

    #[test]
    fn it_moves_but_a_step_changes_little() {
        for k in KINDS {
            let (w, h) = (1260.0, 840.0);
            let mut moved = 0;
            for tick in (0..600).step_by(7) {
                let (a, b) = (frame(k, w, h, tick), frame(k, w, h, tick + 1));
                let same = a.iter().filter(|q| b.contains(q)).count();
                if a != b {
                    moved += 1;
                }
                assert!(same * 100 >= a.len() * 70, "{k:?} tick {tick}: only {same} of {} quads stayed", a.len());
            }
            assert!(moved >= 40, "{k:?} moved on {moved} of 86 steps");
        }
    }

    #[test]
    fn the_styles_draw_the_same_field_at_their_own_scale() {
        let f: Vec<_> = KINDS.iter().map(|k| frame(*k, 1260.0, 840.0, 180)).collect();
        assert!(f[0] != f[1] && f[1] != f[2] && f[0] != f[2]);
        for (k, v) in KINDS.iter().zip(&f) {
            assert_eq!(v.iter().map(|q| q.w.min(q.h) as i32).min(), Some(scale(*k)), "{k:?}: the smallest quad is one pixel of the face");
        }
    }

    #[test]
    fn the_still_frame_is_the_field_and_a_small_window_is_not_empty() {
        for k in KINDS {
            assert!(frame(k, 1260.0, 840.0, still_tick()).len() > 600, "{k:?}");
            assert!(!frame(k, 252.0, 168.0, still_tick()).is_empty(), "{k:?}");
        }
    }

    #[test]
    fn a_tiny_or_absurd_window_is_still_a_valid_one() {
        for k in KINDS {
            for (w, h) in [(0.0, 0.0), (1.0, 1.0), (3.0, 500.0), (500.0, 3.0), (100_000.0, 100_000.0)] {
                let v = frame(k, w, h, 9);
                let (cw, ch) = (w.clamp(1.0, 16384.0), h.clamp(1.0, 16384.0));
                assert!(v.iter().all(|q| q.x + q.w <= cw && q.y + q.h <= ch), "{k:?} {w}x{h}");
                assert!(v.len() < 20_000, "{k:?} {w}x{h}: {}", v.len());
            }
        }
    }
}
