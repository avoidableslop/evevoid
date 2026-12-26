//! The canvas: how a style draws a box. A port of the drawing half of xcywm-px (`gfx.rs`: `notched`, `notched_minus`, `pxbox`, `brackets`,
//! `gauge`, `sep`) onto egui shapes. Everything is an axis-aligned rectangle whose edges sit on whole physical pixels, so nothing is
//! anti-aliased and a notch is a notch, not a diagonal. Coordinates are logical pixels (egui points); at 1.5× a logical pixel is a
//! pixel and a half, and the snapping decides which side of it gets the extra one, as nearest-neighbour scaling does in xcysh.
//!
//! A `Cv` only collects shapes. It draws nothing itself, so a test can read back exactly what a style would paint.

use egui::{Color32, Pos2, Rect, Shape, Vec2, pos2};
use evo_theme::{C, Corners, Kind, Look, Shadow, Theme};

pub fn col(c: C) -> Color32 {
    let [r, g, b, a] = c.rgba();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// what a box is made of; `notch` and `stroke` are in logical pixels
#[derive(Clone, Copy, Debug)]
pub struct BoxStyle {
    pub fill: C,
    pub outline: C,
    pub notch: f32,
    pub stroke: f32,
    pub shadow: f32,
    pub bevel: bool,
    pub pressed: bool,
}

impl BoxStyle {
    pub fn new(fill: C, outline: C) -> BoxStyle {
        BoxStyle { fill, outline, notch: 2.0, stroke: 1.0, shadow: 0.0, bevel: false, pressed: false }
    }
    pub fn shadow(mut self, s: f32) -> Self {
        self.shadow = s;
        self
    }
    pub fn bevel(mut self, b: bool) -> Self {
        self.bevel = b;
        self
    }
    pub fn pressed(mut self, b: bool) -> Self {
        self.pressed = b;
        self
    }
}

pub struct Cv<'a> {
    pub look: &'a Look,
    ppp: f32,
    shapes: Vec<Shape>,
}

/// a rectangle from its corner and size, the way the pixel code writes them
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), Vec2::new(w, h))
}

impl<'a> Cv<'a> {
    pub fn new(look: &'a Look, pixels_per_point: f32) -> Cv<'a> {
        Cv { look, ppp: pixels_per_point.max(0.25), shapes: Vec::new() }
    }

    pub fn theme(&self) -> &Theme {
        &self.look.theme
    }

    pub fn finish(self) -> Shape {
        Shape::Vec(self.shapes)
    }
    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }
    pub fn push(&mut self, s: Shape) {
        self.shapes.push(s);
    }

    /// onto the nearest physical pixel
    pub fn snap(&self, v: f32) -> f32 {
        (v * self.ppp).round() / self.ppp
    }

    /// the accent and the ink of the theme, which the modern style marks its boxes with
    fn mark(&self, i: usize) -> C {
        if i == 0 { self.look.theme.red } else { self.look.theme.text }
    }

    pub fn fill(&mut self, rect: Rect, c: C) {
        if c.a() == 0 {
            return;
        }
        let (x0, y0, x1, y1) = (self.snap(rect.min.x), self.snap(rect.min.y), self.snap(rect.max.x), self.snap(rect.max.y));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        self.shapes.push(Shape::rect_filled(Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)), 0.0, col(c)));
    }

    /// a rectangle whose four corners carry their own colour: a wash. The edges sit on whole pixels like every other box; only the
    /// colour inside runs. Colours are straight (not premultiplied) and may be translucent.
    pub fn wash(&mut self, rect: Rect, tl: C, tr: C, bl: C, br: C) {
        let (x0, y0, x1, y1) = (self.snap(rect.min.x), self.snap(rect.min.y), self.snap(rect.max.x), self.snap(rect.max.y));
        if x1 <= x0 || y1 <= y0 || [tl, tr, bl, br].iter().all(|c| c.a() == 0) {
            return;
        }
        let mut mesh = egui::Mesh::default();
        for (p, c) in [(pos2(x0, y0), tl), (pos2(x1, y0), tr), (pos2(x1, y1), br), (pos2(x0, y1), bl)] {
            mesh.colored_vertex(p, col(c));
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        self.shapes.push(Shape::mesh(mesh));
    }

    /// left to right, `from` to `to`
    pub fn wash_h(&mut self, rect: Rect, from: C, to: C) {
        self.wash(rect, from, to, from, to);
    }

    /// top to bottom, `from` to `to`
    pub fn wash_v(&mut self, rect: Rect, from: C, to: C) {
        self.wash(rect, from, from, to, to);
    }

    pub fn outline(&mut self, rect: Rect, c: C, s: f32) {
        self.fill(r(rect.min.x, rect.min.y, rect.width(), s), c);
        self.fill(r(rect.min.x, rect.max.y - s, rect.width(), s), c);
        self.fill(r(rect.min.x, rect.min.y + s, s, rect.height() - 2.0 * s), c);
        self.fill(r(rect.max.x - s, rect.min.y + s, s, rect.height() - 2.0 * s), c);
    }

    /// a rectangle with its four corners cut by `n`; square corners cut nothing
    pub fn notched(&mut self, rect: Rect, n: f32, c: C) {
        if self.look.style.corners != Corners::Notch || rect.width() <= 2.0 * n || rect.height() <= 2.0 * n {
            return self.fill(rect, c);
        }
        let (x, y, w, h) = (rect.min.x, rect.min.y, rect.width(), rect.height());
        self.fill(r(x + n, y, w - 2.0 * n, h), c);
        self.fill(r(x, y + n, n, h - 2.0 * n), c);
        self.fill(r(rect.max.x - n, y + n, n, h - 2.0 * n), c);
    }

    /// `a` minus `b`: a hard shadow shows through translucent glass as a second frame, so only what `b` does not cover is drawn
    pub fn notched_minus(&mut self, a: Rect, b: Rect, n: f32, c: C) {
        let n = if self.look.style.corners == Corners::Notch { n } else { 0.0 };
        let span = |q: Rect, y: f32| -> Option<(f32, f32)> {
            if y < q.min.y || y >= q.max.y {
                return None;
            }
            let cut = q.width() > 2.0 * n && q.height() > 2.0 * n && (y < q.min.y + n || y >= q.max.y - n);
            Some(if cut { (q.min.x + n, q.max.x - n) } else { (q.min.x, q.max.x) })
        };
        let mut ys = [a.min.y, a.min.y + n, a.max.y - n, a.max.y, b.min.y, b.min.y + n, b.max.y - n, b.max.y].map(|y| y.clamp(a.min.y, a.max.y));
        ys.sort_by(f32::total_cmp);
        for w in ys.windows(2) {
            let (y0, y1) = (w[0], w[1]);
            if y1 <= y0 {
                continue;
            }
            let Some((a0, a1)) = span(a, y0) else { continue };
            match span(b, y0) {
                Some((b0, b1)) if b0 < a1 && b1 > a0 => {
                    if b0 > a0 {
                        self.fill(r(a0, y0, b0 - a0, y1 - y0), c);
                    }
                    if b1 < a1 {
                        self.fill(r(b1, y0, a1 - b1, y1 - y0), c);
                    }
                }
                _ => self.fill(r(a0, y0, a1 - a0, y1 - y0), c),
            }
        }
    }

    /// concentric one-pixel rings that fade outwards; none under the panel, so the glass does not darken
    fn soft_shadow(&mut self, rect: Rect, spread: i32) {
        let c = self.look.theme.shade;
        for i in 1..=spread {
            let k = (spread - i + 1) as f32 / spread as f32;
            let ring = c.fade(0.55 * k * k);
            let i = i as f32;
            let o = Rect::from_min_max(rect.min - Vec2::splat(i), rect.max + Vec2::splat(i));
            self.outline(o, ring, 1.0);
        }
    }

    pub fn pxbox(&mut self, rect: Rect, st: &BoxStyle) {
        let style = self.look.style;
        let n = if style.corners == Corners::Notch { st.notch } else { 0.0 };
        if st.shadow > 0.0 && !st.pressed {
            match style.shadow {
                Shadow::Hard => self.notched_minus(rect.translate(Vec2::splat(st.shadow)), rect, n, self.look.theme.shade),
                Shadow::Soft => self.soft_shadow(rect, (st.shadow * 3.0) as i32),
                Shadow::Off => {}
            }
        }
        self.notched(rect, n, st.fill);
        if st.bevel && style.bevel {
            let hi = st.fill.lerp(C(0xffffffff), if st.pressed { 0.0 } else { 0.22 });
            let lo = st.fill.lerp(C(0xff000000), if st.pressed { 0.1 } else { 0.45 });
            let m = n;
            let (x, y, w, h) = (rect.min.x, rect.min.y, rect.width(), rect.height());
            self.fill(r(x + m, y, w - 2.0 * m, 1.0), hi);
            self.fill(r(x, y + m, 1.0, h - 2.0 * m), hi);
            self.fill(r(x + m, rect.max.y - 1.0, w - 2.0 * m, 1.0), lo);
            self.fill(r(rect.max.x - 1.0, y + m, 1.0, h - 2.0 * m), lo);
        }
        let s = st.stroke;
        if s > 0.0 && st.outline.a() > 0 {
            let o = st.outline;
            if style.corners == Corners::Notch {
                let (x, y, w, h) = (rect.min.x, rect.min.y, rect.width(), rect.height());
                self.fill(r(x + n, y, w - 2.0 * n, s), o);
                self.fill(r(x + n, rect.max.y - s, w - 2.0 * n, s), o);
                self.fill(r(x, y + n, s, h - 2.0 * n), o);
                self.fill(r(rect.max.x - s, y + n, s, h - 2.0 * n), o);
                if n > s {
                    let k = n - s;
                    self.fill(r(x + s, y + s, k, k), o);
                    self.fill(r(rect.max.x - n, y + s, k, k), o);
                    self.fill(r(x + s, rect.max.y - n, k, k), o);
                    self.fill(r(rect.max.x - n, rect.max.y - n, k, k), o);
                }
            } else {
                self.outline(rect, o, s);
            }
        }
        if style.kind == Kind::Modern && st.shadow >= 3.0 {
            self.fill(r(rect.min.x, rect.min.y, rect.width(), 1.0), self.mark(0).alpha(0.8));
            if rect.width().min(rect.height()) >= 130.0 {
                self.brackets(rect.shrink(5.0), 7.0, self.mark(1).alpha(0.34));
            }
        }
    }

    /// marks in the four corners of a frame
    pub fn brackets(&mut self, rect: Rect, len: f32, c: C) {
        if rect.width() < 12.0 * len || rect.height() < 10.0 * len {
            return;
        }
        for (x, x1) in [(rect.min.x, rect.min.x), (rect.max.x - len, rect.max.x - 1.0)] {
            for (y, y1) in [(rect.min.y, rect.min.y + 1.0), (rect.max.y - 1.0, rect.max.y - len)] {
                self.fill(r(x, y, len, 1.0), c);
                self.fill(r(x1, y1, 1.0, len - 1.0), c);
            }
        }
    }

    /// a bar: a hairline in modern, dashes in terminal, a solid notched bar or hard cells in pixel
    pub fn gauge(&mut self, rect: Rect, segments: i32, value: f32, c: C, empty: C, gap: f32) {
        let v = value.clamp(0.0, 1.0);
        let style = self.look.style;
        if style.kind == Kind::Modern {
            let line = r(rect.min.x, rect.center().y - 1.0, rect.width(), rect.height().min(3.0));
            self.fill(line, empty);
            return self.fill(r(line.min.x, line.min.y, (rect.width() * v).round(), line.height()), c);
        }
        if style.kind == Kind::Terminal {
            let n = ((rect.width() / 6.0) as i32).max(1);
            for i in 0..n {
                let on = (i as f32) < v * n as f32;
                let (h, c) = if on { (rect.height(), c) } else { (2.0, empty) };
                self.fill(r(rect.min.x + i as f32 * 6.0, rect.center().y - h / 2.0, 4.0, h), c);
            }
            return;
        }
        if !style.cells {
            self.notched(rect, 2.0, empty);
            let fw = (rect.width() * v).round();
            if fw > 0.0 {
                self.notched(r(rect.min.x, rect.min.y, fw, rect.height()), 2.0, c);
            }
            return;
        }
        let cw = (rect.width() / segments.max(1) as f32).floor();
        for i in 0..segments {
            let x = rect.min.x + i as f32 * cw;
            let cell = r(x, rect.min.y, cw - gap, rect.height());
            self.fill(cell, empty);
            let amount = (v * segments as f32 - i as f32).clamp(0.0, 1.0);
            let fw = (cell.width() * amount).round();
            if fw > 0.0 {
                self.fill(r(x, rect.min.y, fw, rect.height()), c);
                self.fill(r(x, rect.min.y, fw, 1.0), c.lerp(C(0xffffffff), 0.35));
            }
        }
    }

    /// a divider between things on a line
    pub fn sep(&mut self, x: f32, cy: f32, c: C) {
        if matches!(self.look.style.kind, Kind::Terminal | Kind::Modern) {
            return self.fill(r(x, cy - 6.0, 1.0, 12.0), c);
        }
        for i in 0..4 {
            self.fill(r(x, cy - 8.0 + i as f32 * 4.0, 2.0, 2.0), c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use evo_theme::{Kind, Settings};

    fn look(kind: Kind) -> Look {
        Look::build(&Settings { kind, ..Settings::default() }, None)
    }

    /// the filled rectangles a canvas collected, as (x0, y0, x1, y1, rgba)
    fn rects(cv: &Cv) -> Vec<(f32, f32, f32, f32, [u8; 4])> {
        cv.shapes()
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(q) => Some((q.rect.min.x, q.rect.min.y, q.rect.max.x, q.rect.max.y, q.fill.to_srgba_unmultiplied())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn every_edge_lands_on_a_physical_pixel_at_any_scale() {
        for ppp in [1.0, 1.25, 1.5, 2.0, 2.5, 3.0] {
            for k in Kind::ALL {
                let l = look(k);
                let mut cv = Cv::new(&l, ppp);
                let t = l.theme;
                cv.pxbox(r(10.3, 20.7, 200.4, 100.2), &BoxStyle::new(t.panel, t.border).shadow(6.0).bevel(true));
                cv.gauge(r(12.0, 12.0, 133.0, 12.0), 12, 0.43, t.red, t.surface, 2.0);
                for (x0, y0, x1, y1, _) in rects(&cv) {
                    for v in [x0, y0, x1, y1] {
                        let phys = v * ppp;
                        assert!((phys - phys.round()).abs() < 1e-3, "{k:?} at {ppp}x: {v} is {phys} physical pixels");
                    }
                }
            }
        }
    }

    #[test]
    fn a_notched_box_is_three_rectangles_and_cuts_every_corner() {
        let l = look(Kind::Pixel);
        let mut cv = Cv::new(&l, 1.0);
        cv.notched(r(0.0, 0.0, 10.0, 8.0), 2.0, C::hex(0xffffff));
        let got: Vec<_> = rects(&cv).iter().map(|q| (q.0, q.1, q.2, q.3)).collect();
        assert_eq!(got, [(2.0, 0.0, 8.0, 8.0), (0.0, 2.0, 2.0, 6.0), (8.0, 2.0, 10.0, 6.0)]);
    }

    #[test]
    fn square_corners_cut_nothing_and_hard_shadows_are_a_pixel_style_thing() {
        for (k, notch) in [(Kind::Pixel, true), (Kind::Terminal, false), (Kind::Modern, false)] {
            let l = look(k);
            let mut cv = Cv::new(&l, 1.0);
            cv.notched(r(0.0, 0.0, 10.0, 8.0), 2.0, C::hex(0xffffff));
            assert_eq!(rects(&cv).len(), if notch { 3 } else { 1 }, "{k:?}");
        }
        let (lp, lt) = (look(Kind::Pixel), look(Kind::Terminal));
        let (mut hard, mut off) = (Cv::new(&lp, 1.0), Cv::new(&lt, 1.0));
        let st = BoxStyle::new(C::hex(0x101010), C::hex(0x303030)).shadow(2.0);
        hard.pxbox(r(0.0, 0.0, 40.0, 30.0), &st);
        off.pxbox(r(0.0, 0.0, 40.0, 30.0), &st);
        assert!(rects(&hard).iter().any(|q| q.4 == look(Kind::Pixel).theme.shade.rgba()), "pixel draws its hard shadow");
        assert!(rects(&off).iter().all(|q| q.4 != look(Kind::Terminal).theme.shade.rgba()), "terminal has none");
    }

    #[test]
    fn the_hard_shadow_never_paints_under_its_box() {
        let l = look(Kind::Pixel);
        let mut cv = Cv::new(&l, 1.0);
        let b = r(10.0, 10.0, 40.0, 30.0);
        cv.notched_minus(b.translate(Vec2::splat(3.0)), b, 2.0, C::hex(0xff0000));
        for (x0, y0, x1, y1, _) in rects(&cv) {
            // every shadow rectangle lies outside the box, where the box's own corner cuts do not count as inside
            let inside = x0 < b.max.x - 2.0 && x1 > b.min.x + 2.0 && y0 < b.max.y - 2.0 && y1 > b.min.y + 2.0 && x0 >= b.min.x && y0 >= b.min.y;
            assert!(!inside, "({x0},{y0})-({x1},{y1}) is under the box");
        }
        let area: f32 = rects(&cv).iter().map(|q| (q.2 - q.0) * (q.3 - q.1)).sum();
        // an L of width 3 around a 40 x 30 box, less the cut corners: more than nothing, far less than the whole
        assert!(area > 150.0 && area < 400.0, "{area}");
    }

    #[test]
    fn modern_marks_big_panels_with_an_accent_line_and_corner_brackets() {
        let l = look(Kind::Modern);
        let mut cv = Cv::new(&l, 1.0);
        let t = l.theme;
        cv.pxbox(r(0.0, 0.0, 400.0, 200.0), &BoxStyle::new(t.panel, t.border).shadow(6.0));
        let line = rects(&cv).into_iter().rev().find(|q| q.1 == 0.0 && q.3 == 1.0 && q.2 == 400.0).expect("the line on top, drawn after the outline");
        // egui keeps colours premultiplied, so a translucent colour comes back within one step
        assert!(line.4[..3].iter().zip(&t.red.rgba()[..3]).all(|(a, b)| a.abs_diff(*b) <= 1), "{:?} vs {:?}", line.4, t.red.rgba());
        let mut small = Cv::new(&l, 1.0);
        small.pxbox(r(0.0, 0.0, 100.0, 60.0), &BoxStyle::new(t.panel, t.border).shadow(6.0));
        assert!(rects(&small).len() < rects(&cv).len(), "small ones get no brackets");
    }

    #[test]
    fn a_gauge_fills_in_proportion_in_every_style() {
        for k in Kind::ALL {
            let l = look(k);
            let t = l.theme;
            let filled = |v: f32| {
                let mut cv = Cv::new(&l, 1.0);
                cv.gauge(r(0.0, 0.0, 120.0, 12.0), 10, v, t.red, t.surface, 2.0);
                rects(&cv).iter().filter(|q| q.4[..3] == t.red.rgba()[..3]).map(|q| (q.2 - q.0) * (q.3 - q.1)).sum::<f32>()
            };
            let (a, b, c) = (filled(0.0), filled(0.5), filled(1.0));
            assert!(a < b && b < c, "{k:?}: {a} {b} {c}");
        }
    }
}
