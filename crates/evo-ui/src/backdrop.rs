//! The backdrop on the screen. `evo-theme` says which rectangles the field of glyphs is made of at a tick; this turns them into one mesh
//! in the background layer (one draw call on the GPU, whatever the number of rectangles). The panels are glass while it is there
//! ([`plate`]), so the field is seen through them and not only around them.
//!
//! It costs nothing when it is off: no scene, no mesh, no repaint, and the panels are solid again. When it is still it is built once.
//! When it moves it is built once per tick (ten a second), however often the window is drawn, and a window that is not in focus stops
//! asking.

use std::sync::Arc;
use std::time::Duration;

use egui::{Color32, Context, Id, LayerId, Mesh, Painter, Pos2, Rect, Shape, pos2};
use evo_theme::backdrop::{self, Mode, Quad, Tone};
use evo_theme::{C, Kind, Look};

use crate::cv::col;

/// how much of its colour a panel keeps when there is a backdrop behind it; the rest is glass
pub const PANEL: f32 = 0.45;
/// the same for a module tile at rest, which sits on a panel: mostly its own colour, with the field faintly through it
pub const TILE: f32 = 0.80;
/// the same for the bar and the footer, which carry the command line and the status
pub const BAR: f32 = 0.82;

/// `c` as the colour of a plate: glass over a backdrop, itself without one.
///
/// Glass only lets the field through; it must not make the panel duller than it was. Laid over the plain background a plate that keeps
/// `keep` of its colour would come out darker than the solid one, and the panel would lose its separation from the window around it.
/// So the colour is lifted by what the glass lets through of the background (`(c - bg·(1-keep)) / keep`): over the plain
/// background it comes out as the solid colour exactly, and over a glyph it comes out a little brighter, which is the field showing.
pub fn plate(ctx: &Context, c: C, keep: f32) -> C {
    match Frame::current(ctx) {
        Some(f) => glass(c, f.bg, keep),
        None => c,
    }
}

/// a module tile at rest: glass over the panel it sits on while there is a backdrop, solid without one
pub fn tile_plate(ctx: &Context, c: C, panel: C) -> C {
    if Frame::current(ctx).is_some() { glass(c, panel, TILE) } else { c }
}

/// `c` as glass that keeps `keep` of itself over `under`, lifted so that over a plain `under` it looks like the solid `c`
pub fn glass(c: C, under: C, keep: f32) -> C {
    let keep = keep.clamp(0.05, 1.0);
    let lift = |s: u32| {
        let (c, b) = (((c.0 >> s) & 255) as f32, ((under.0 >> s) & 255) as f32);
        (((c - b * (1.0 - keep)) / keep).clamp(0.0, 255.0) + 0.5) as u32
    };
    C(c.0 & 0xff00_0000 | lift(16) << 16 | lift(8) << 8 | lift(0)).fade(keep)
}

fn rgb(look: &Look) -> [[u8; 3]; 2] {
    let t = &look.theme;
    [t.text_dim, t.red].map(|c| {
        let [r, g, b, _] = c.rgba();
        [r, g, b]
    })
}

fn tone_index(t: Tone) -> usize {
    match t {
        Tone::Dim => 0,
        Tone::Accent => 1,
    }
}

/// quads at `origin` as rectangles whose edges sit on whole physical pixels and are at least one pixel thick, with their colours
fn rects(quads: &[Quad], origin: Pos2, look: &Look, ppp: f32, out: &mut Vec<(Rect, Color32)>) {
    let ppp = ppp.max(0.25);
    let snap = |v: f32| (v * ppp).round() / ppp;
    let tones = rgb(look);
    out.clear();
    out.reserve(quads.len());
    for q in quads {
        let (x0, y0) = (snap(origin.x + q.x), snap(origin.y + q.y));
        let (x1, y1) = (snap(origin.x + q.x + q.w).max(x0 + 1.0 / ppp), snap(origin.y + q.y + q.h).max(y0 + 1.0 / ppp));
        let [r, g, b] = tones[tone_index(q.tone)];
        out.push((Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)), Color32::from_rgba_unmultiplied(r, g, b, q.a)));
    }
}

fn mesh_of(rs: &[(Rect, Color32)]) -> Mesh {
    let mut m = Mesh::default();
    m.reserve_triangles(rs.len() * 2);
    m.reserve_vertices(rs.len() * 4);
    for (r, c) in rs {
        m.add_colored_rect(*r, *c);
    }
    m
}

/// the frame in force: what the window draws, and by its presence what tells the panels to be glass
#[derive(Debug)]
pub struct Frame {
    quads: usize,
    mesh: Arc<Mesh>,
    /// the plain background the field is drawn on, which glass is measured against
    bg: C,
}

fn slot() -> Id {
    Id::unique("evevoid-backdrop-frame")
}

impl Frame {
    /// the frame of this window now, when there is one
    pub fn current(ctx: &Context) -> Option<Arc<Frame>> {
        ctx.data(|d| d.get_temp::<Arc<Frame>>(slot()))
    }

    pub fn quads(&self) -> usize {
        self.quads
    }
}

#[derive(Clone, PartialEq)]
struct Key {
    kind: Kind,
    size: [u32; 2],
    ppp: u32,
    tick: u64,
    inner: bool,
    tones: [[u8; 3]; 2],
    bg: C,
}

/// the backdrop of one window: what it last built, so a frame is built once per tick and not once per draw
#[derive(Default)]
pub struct Backdrop {
    key: Option<Key>,
    scratch: Vec<Quad>,
    frame: Option<Arc<Frame>>,
}

impl Backdrop {
    /// what is drawn now, or none when it is off
    pub fn frame(&self) -> Option<&Arc<Frame>> {
        self.frame.as_ref()
    }

    /// Draws the backdrop of this window into the background layer, before anything else of the frame. `secs` is the time of the scene;
    /// `schedule` lets a moving one ask to be drawn again when its next tick comes (a still picture has no use for it); `inner` is any
    /// page but the home screen, where the field is quieter.
    pub fn paint(&mut self, ctx: &Context, look: &Look, mode: Mode, secs: f64, schedule: bool, inner: bool) {
        if mode == Mode::Off {
            if self.frame.take().is_some() {
                ctx.data_mut(|d| d.remove::<Arc<Frame>>(slot()));
            }
            self.key = None;
            return;
        }
        let kind = look.style.kind;
        let screen = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let tick = if mode == Mode::Still { backdrop::still_tick() } else { backdrop::tick_at(secs, look.anim_speed) };
        let key =
            Key { kind, size: [screen.width().to_bits(), screen.height().to_bits()], ppp: ppp.to_bits(), tick, inner, tones: rgb(look), bg: look.theme.bg };
        if self.key.as_ref() != Some(&key) || self.frame.is_none() {
            backdrop::scene(kind, screen.width(), screen.height(), tick, inner, &mut self.scratch);
            let mut rs = Vec::new();
            rects(&self.scratch, screen.min, look, ppp, &mut rs);
            let mesh = Arc::new(mesh_of(&rs));
            let frame = Arc::new(Frame { quads: rs.len(), mesh, bg: look.theme.bg });
            ctx.data_mut(|d| d.insert_temp(slot(), frame.clone()));
            self.frame = Some(frame);
            self.key = Some(key);
        }
        if let Some(f) = &self.frame {
            let p = ctx.layer_painter(LayerId::background());
            p.rect_filled(screen, 0.0, col(look.theme.bg));
            p.add(Shape::Mesh(f.mesh.clone()));
        }
        // a window nobody is looking at stops the clock; it picks the scene up where the clock is when it is looked at again
        if schedule && mode == Mode::Live && ctx.input(|i| i.focused) {
            ctx.request_repaint_after(Duration::from_secs_f64(backdrop::next_in(secs, look.anim_speed).max(0.001)));
        }
    }
}

/// the rectangles of a small window onto a style's scene: `look`'s style at `tick`, kept inside `rect`
pub fn tile_rects(rect: Rect, look: &Look, tick: u64, ppp: f32) -> Vec<(Rect, Color32)> {
    let mut quads = Vec::new();
    backdrop::scene(look.style.kind, rect.width(), rect.height(), tick, false, &mut quads);
    let mut rs = Vec::new();
    rects(&quads, rect.min, look, ppp, &mut rs);
    // snapping may push an edge a pixel out: the tile keeps to its own rectangle
    for (r, _) in &mut rs {
        *r = r.intersect(rect);
    }
    rs.retain(|(r, _)| r.width() > 0.0 && r.height() > 0.0);
    rs
}

/// a small window onto a style's scene, for the Look page
pub fn tile(painter: &Painter, rect: Rect, look: &Look, tick: u64) {
    painter.add(Shape::mesh(mesh_of(&tile_rects(rect, look, tick, painter.ctx().pixels_per_point()))));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{RawInput, vec2};
    use evo_theme::Settings;

    fn screen() -> RawInput {
        RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(640.0, 360.0))), ..RawInput::default() }
    }

    fn run(ctx: &Context, f: impl FnOnce(&Context)) -> egui::FullOutput {
        let mut f = Some(f);
        let mut out = ctx.run_ui(screen(), |ui| {
            if let Some(f) = f.take() {
                f(ui.ctx());
            }
        });
        out.textures_delta.clear();
        out
    }

    fn look(kind: Kind) -> Look {
        Look::build(&Settings { kind, ..Settings::default() }, None)
    }

    #[test]
    fn edges_sit_on_whole_physical_pixels_and_nothing_is_thinner_than_one() {
        for ppp in [1.0f32, 1.25, 1.5, 2.0, 3.0] {
            for kind in [Kind::Modern, Kind::Terminal, Kind::Pixel] {
                let mut quads = Vec::new();
                backdrop::scene(kind, 640.0, 360.0, 300, false, &mut quads);
                let mut rs = Vec::new();
                rects(&quads, pos2(0.0, 0.0), &look(kind), ppp, &mut rs);
                assert_eq!(rs.len(), quads.len());
                for (r, c) in rs {
                    for v in [r.min.x, r.min.y, r.max.x, r.max.y] {
                        let px = v * ppp;
                        assert!((px - px.round()).abs() < 1e-3, "{kind:?} at {ppp}: {r:?} is off the pixel grid");
                    }
                    assert!(r.width() * ppp >= 0.999 && r.height() * ppp >= 0.999, "{kind:?} at {ppp}: {r:?}");
                    assert!(c.a() <= backdrop::MAX_ALPHA, "{c:?}");
                }
            }
        }
    }

    #[test]
    fn off_builds_nothing_and_still_builds_once() {
        let ctx = Context::default();
        let l = look(Kind::Modern);
        let mut b = Backdrop::default();
        run(&ctx, |c| b.paint(c, &l, Mode::Off, 3.0, true, false));
        assert!(b.frame().is_none() && Frame::current(&ctx).is_none(), "nothing exists when it is off");
        run(&ctx, |c| b.paint(c, &l, Mode::Still, 3.0, true, false));
        let first = b.frame().cloned().expect("still has a frame");
        assert!(first.quads() > 100);
        assert!(Frame::current(&ctx).is_some_and(|f| Arc::ptr_eq(&f, &first)), "the panels get the same one");
        run(&ctx, |c| b.paint(c, &l, Mode::Still, 99.0, true, false));
        assert!(Arc::ptr_eq(b.frame().unwrap(), &first), "a still frame is never rebuilt, whatever the time");
        run(&ctx, |c| b.paint(c, &l, Mode::Off, 99.0, true, false));
        assert!(b.frame().is_none() && Frame::current(&ctx).is_none(), "off takes it away again");
    }

    #[test]
    fn a_live_frame_is_built_once_a_tick() {
        let ctx = Context::default();
        let l = look(Kind::Pixel);
        let mut b = Backdrop::default();
        run(&ctx, |c| b.paint(c, &l, Mode::Live, 10.0, false, false));
        let a = b.frame().cloned().unwrap();
        run(&ctx, |c| b.paint(c, &l, Mode::Live, 10.0 + 0.5 / backdrop::FPS, false, false));
        assert!(Arc::ptr_eq(b.frame().unwrap(), &a), "a draw inside the same tick reuses the frame");
        run(&ctx, |c| b.paint(c, &l, Mode::Live, 10.0 + 1.2 / backdrop::FPS, false, false));
        assert!(!Arc::ptr_eq(b.frame().unwrap(), &a), "the next tick builds the next frame");
        let other = Look::build(&Settings { kind: Kind::Pixel, palette: "moss".into(), ..Settings::default() }, None);
        let before = b.frame().cloned().unwrap();
        run(&ctx, |c| b.paint(c, &other, Mode::Live, 10.0 + 1.2 / backdrop::FPS, false, false));
        assert!(!Arc::ptr_eq(b.frame().unwrap(), &before), "another theme is another frame");
    }

    #[test]
    fn the_speed_of_the_look_is_the_speed_of_the_scene() {
        let ctx = Context::default();
        let mut slow = look(Kind::Modern);
        slow.anim_speed = 0.5;
        let fast = Look { anim_speed: 4.0, ..slow.clone() };
        let (mut a, mut b) = (Backdrop::default(), Backdrop::default());
        run(&ctx, |c| a.paint(c, &slow, Mode::Live, 8.0, false, false));
        run(&ctx, |c| b.paint(c, &fast, Mode::Live, 8.0, false, false));
        assert_ne!(a.key.as_ref().map(|k| k.tick), b.key.as_ref().map(|k| k.tick));
        assert_eq!(a.key.as_ref().map(|k| k.tick), Some(backdrop::tick_at(8.0, 0.5)));
    }

    #[test]
    fn a_moving_scene_asks_to_be_drawn_again_and_the_others_do_not() {
        let l = look(Kind::Terminal);
        for (mode, schedule, asks) in [(Mode::Live, true, true), (Mode::Live, false, false), (Mode::Still, true, false), (Mode::Off, true, false)] {
            let ctx = Context::default();
            let mut b = Backdrop::default();
            // the first frames of a context ask to be drawn again to settle themselves; the one after them shows whether the backdrop asked
            for _ in 0..4 {
                run(&ctx, |_| {});
            }
            let out = run(&ctx, |c| b.paint(c, &l, mode, 2.0, schedule, false));
            let wait = out.viewport_output.values().next().map(|v| v.repaint_delay).unwrap_or(Duration::MAX);
            assert_eq!(wait < Duration::from_secs(1), asks, "{mode:?} schedule {schedule}: {wait:?}");
            if asks {
                assert!(wait <= Duration::from_secs_f64(1.0 / backdrop::FPS + 1e-3), "{wait:?}: no later than the next tick");
            }
        }
    }

    #[test]
    fn a_window_nobody_is_looking_at_stops_asking_for_frames() {
        let l = look(Kind::Terminal);
        for (focused, asks) in [(true, true), (false, false)] {
            let ctx = Context::default();
            let mut b = Backdrop::default();
            let raw = || RawInput { focused, ..screen() };
            let go = |f: &mut dyn FnMut(&Context)| {
                let mut out = ctx.run_ui(raw(), |ui| f(ui.ctx()));
                out.textures_delta.clear();
                out
            };
            for _ in 0..4 {
                go(&mut |_| {});
            }
            let out = go(&mut |c| b.paint(c, &l, Mode::Live, 2.0, true, false));
            let wait = out.viewport_output.values().next().map(|v| v.repaint_delay).unwrap_or(Duration::MAX);
            assert_eq!(wait < Duration::from_secs(1), asks, "focused {focused}: {wait:?}");
            // it still draws what it has: only the asking stops
            assert!(b.frame().is_some());
        }
    }

    #[test]
    fn a_plate_is_glass_only_while_a_backdrop_is_behind_it() {
        let ctx = Context::default();
        let l = look(Kind::Modern);
        let mut b = Backdrop::default();
        let solid = l.theme.panel;
        assert_eq!(solid.a(), 255);
        run(&ctx, |c| {
            assert_eq!(plate(c, solid, PANEL), solid, "no backdrop yet: solid");
            b.paint(c, &l, Mode::Live, 1.0, false, false);
            let glass = plate(c, solid, PANEL);
            assert_eq!(glass.a(), (255.0 * PANEL).round() as u32, "a part of it stays");
            // over the plain background the glass comes out as the solid plate, give or take a rounding step
            let over = |s: u32| {
                let (g, b) = (((glass.0 >> s) & 255) as f32, ((l.theme.bg.0 >> s) & 255) as f32);
                let k = glass.a() as f32 / 255.0;
                g * k + b * (1.0 - k)
            };
            for s in [16, 8, 0] {
                let want = ((solid.0 >> s) & 255) as f32;
                assert!((over(s) - want).abs() <= 1.5, "channel {s}: {} vs {want}", over(s));
            }
            assert!(plate(c, solid, BAR).a() > glass.a(), "the bar keeps more than a panel");
        });
        run(&ctx, |c| {
            assert!(plate(c, solid, PANEL).a() < 255, "it lasts while it is drawn");
            b.paint(c, &l, Mode::Off, 1.0, false, false);
            assert_eq!(plate(c, solid, PANEL), solid, "off: solid again");
        });
    }

    #[test]
    fn a_tile_stays_inside_its_rectangle() {
        let rect = Rect::from_min_max(pos2(40.0, 30.0), pos2(340.0, 148.0));
        for ppp in [1.0, 1.5] {
            for kind in [Kind::Modern, Kind::Terminal, Kind::Pixel] {
                let mut total = 0;
                for tick in 200..240 {
                    let rs = tile_rects(rect, &look(kind), tick, ppp);
                    assert!(rs.iter().all(|(r, _)| rect.contains_rect(*r)), "{kind:?} drew outside its tile");
                    total += rs.len();
                }
                assert!(total / 40 > 8, "{kind:?}: {} quads on average", total / 40);
            }
        }
    }
}
