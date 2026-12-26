//! The parts every screen is made of, drawn in the voice of the style in force: buttons, switches, sliders, section marks, panels, cards,
//! fields. A port of `ui.rs` of xcywm-px (`button`, `lined_box`, `toggle`, `switch`, `section`, `slider`, `field`, `frame`, `tile`, `card`):
//! the colours, the sizes and the three ways of being "on" are the original's; egui supplies the layout, the pointer and the keyboard.

use std::sync::Arc;

use egui::epaint::text::{LayoutJob, TextFormat};
use egui::{Align, Frame, Galley, Id, Key, Margin, Rect, Response, Role, Sense, Shape, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use evo_theme::theme::{WHITE, lightness};
use evo_theme::{C, Kind, Theme};

use crate::cv::{BoxStyle, Cv, col, r};
use crate::skin::Skin;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Plain,
    Primary,
    Danger,
    Ghost,
}

/// text laid out in one line
pub fn galley(ui: &Ui, text: &str, font: &egui::FontId, c: C) -> Arc<Galley> {
    ui.painter().layout_no_wrap(text.to_string(), font.clone(), col(c))
}

/// the style's small label: spaced capitals in modern, plain text elsewhere
pub fn label_galley(ui: &Ui, sk: &Skin, text: &str, c: C) -> Arc<Galley> {
    if sk.look.style.kind != Kind::Modern {
        return galley(ui, text, &sk.faces.label, c);
    }
    let mut job = LayoutJob::simple_singleline(text.to_uppercase(), sk.faces.label.clone(), col(c));
    for s in &mut job.sections {
        s.format = TextFormat { extra_letter_spacing: 1.0, ..s.format.clone() };
    }
    ui.painter().layout_job(job)
}

/// capitals with air between the letters, the way eve.xcy.cx sets its small labels (`.2em` there; `spacing` is in logical pixels here)
pub fn spaced(ui: &Ui, text: &str, font: &egui::FontId, c: C, spacing: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_uppercase(), font.clone(), col(c));
    for s in &mut job.sections {
        s.format = TextFormat { extra_letter_spacing: spacing, ..s.format.clone() };
    }
    ui.painter().layout_job(job)
}

/// text with its top-left corner on a whole pixel; returns its width
pub fn text(cv: &mut Cv, g: Arc<Galley>, x: f32, y: f32) -> f32 {
    let w = g.size().x;
    cv.push(Shape::galley(pos2(cv.snap(x), cv.snap(y)), g, egui::Color32::PLACEHOLDER));
    w
}

/// vertically centred in `rect`, starting at `x`
pub fn text_mid(cv: &mut Cv, g: Arc<Galley>, x: f32, rect: Rect) -> f32 {
    let y = rect.center().y - g.size().y / 2.0;
    text(cv, g, x, y)
}

pub fn text_center(cv: &mut Cv, g: Arc<Galley>, rect: Rect) -> f32 {
    let x = rect.center().x - g.size().x / 2.0;
    text_mid(cv, g, x, rect)
}

pub fn text_right(cv: &mut Cv, g: Arc<Galley>, rect: Rect) -> f32 {
    let x = rect.max.x - g.size().x;
    text_mid(cv, g, x, rect)
}

fn paint(ui: &Ui, cv: Cv) {
    ui.painter().add(cv.finish());
}

/// white or near-black, whichever reads better on `fill`
fn on_deep(fill: C) -> C {
    if lightness(fill) > 0.6 { C::hex(0x0b0909) } else { WHITE }
}

/// a button. `selected` is "on": a chosen row, the current tab.
pub fn button(ui: &mut Ui, label: &str, tone: Tone, selected: bool, enabled: bool) -> Response {
    let sk = Skin::get(ui.ctx());
    let look = &sk.look;
    let t = look.theme;
    let g = galley(ui, label, &sk.faces.body, t.text);
    let size = vec2((g.size().x + 28.0).max(64.0), 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = enabled && resp.hovered();
    let down = hov && resp.is_pointer_button_down_on();
    let h = if hov { 1.0 } else { 0.0 };
    let mut base = match tone {
        Tone::Primary => t.red,
        Tone::Danger => t.err,
        Tone::Ghost => C(0),
        Tone::Plain => t.surface,
    };
    if selected {
        base = if t.light && label.is_empty() { t.selection } else { t.blood };
    }
    if !enabled {
        base = base.lerp(t.surface, 0.7);
    }
    let fill = if tone == Tone::Ghost && !selected {
        t.selection.alpha(0.6 * h)
    } else if tone == Tone::Primary && !selected {
        base.lerp(t.ember, h * 0.45)
    } else {
        base.lerp(t.surface_hi, h)
    };
    let mut fg = if !enabled {
        if t.light { t.text_dim.lerp(t.text_faint, 0.35) } else { t.text_faint }
    } else if tone == Tone::Ghost && !selected {
        t.text_dim.lerp(t.text_hi, h)
    } else if tone == Tone::Plain && !selected {
        t.text
    } else if tone == Tone::Primary && !selected {
        t.on_accent
    } else {
        on_deep(fill)
    };
    let kind = look.style.kind;
    let lined = matches!(kind, Kind::Terminal | Kind::Modern) && (tone != Tone::Ghost || selected);
    let mut cv = Cv::new(look, ui.ctx().pixels_per_point());
    if lined {
        fg = lined_box(&mut cv, rect, tone, selected, enabled, hov, &t);
    }
    let d = if down { 1.0 } else { 0.0 };
    if !lined && (tone != Tone::Ghost || selected || hov) {
        let solid = tone != Tone::Ghost || selected;
        let outline = if tone == Tone::Plain && !selected { t.border.lerp(t.red, h) } else { C(0) };
        let st = BoxStyle::new(fill, outline).shadow(if solid { 2.0 } else { 0.0 }).bevel(solid).pressed(down);
        cv.pxbox(rect.translate(vec2(d, d)), &st);
    }
    let g = galley(ui, label, &sk.faces.body, fg);
    text_center(&mut cv, g, rect.translate(vec2(d, d)));
    paint(ui, cv);
    resp
}

/// a button of the styles that draw with lines; returns the ink to write on it
fn lined_box(cv: &mut Cv, rect: Rect, tone: Tone, selected: bool, enabled: bool, hov: bool, t: &Theme) -> C {
    let term = cv.look.style.kind == Kind::Terminal;
    let c = match tone {
        _ if !enabled => t.text_faint,
        Tone::Danger => t.err,
        Tone::Plain | Tone::Ghost if !selected => t.text,
        _ => t.red,
    };
    let loud = enabled && (selected || matches!(tone, Tone::Primary | Tone::Danger));
    let solid = term && enabled && (selected || hov);
    let (fill, line) = match (term, loud) {
        _ if solid => (c, c),
        (true, _) if selected => (t.selection, c),
        (true, true) => (t.code_bg, c),
        (true, false) => (t.code_bg, t.border),
        (false, true) => (t.panel.lerp(c, if hov { 0.26 } else { 0.14 }), c),
        (false, false) => (if hov { t.surface_hi } else { t.surface }, t.border.lerp(t.red, if hov { 0.7 } else { 0.0 })),
    };
    cv.pxbox(rect, &BoxStyle::new(fill, line));
    if solid { Theme::over(c) } else { t.legible(c) }
}

/// (fill, edge, ink) of a thing that is on: a solid accent, or its tint in modern
pub fn lit(look: &evo_theme::Look) -> (C, C, C) {
    let t = look.theme;
    match look.style.kind {
        Kind::Modern => (t.panel.lerp(t.red, 0.22), t.red, t.accent_text().lerp(t.text_hi, 0.42)),
        Kind::Terminal => (t.red, t.red, Theme::over(t.red)),
        Kind::Pixel => (t.red, t.ember, t.on_accent),
    }
}

/// the box of a yes/no, 16 px square (modern: a little switch)
fn switch(cv: &mut Cv, ui: &Ui, sk: &Skin, b: Rect, on: bool, hov: bool) {
    let t = sk.look.theme;
    let line = if hov { t.red } else { t.border };
    match sk.look.style.kind {
        Kind::Terminal => {
            let g = galley(ui, if on { "[x]" } else { "[ ]" }, &sk.faces.body, if on || hov { t.accent_text() } else { t.text_dim });
            text_center(cv, g, Rect::from_min_size(b.min - vec2(4.0, 2.0), vec2(28.0, 20.0)));
        }
        Kind::Modern => {
            let w = r(b.min.x, b.min.y + 2.0, 20.0, 12.0);
            let (fill, edge, dot) = if on { (t.panel.lerp(t.red, 0.22), t.red, t.red) } else { (t.code_bg, line, t.dim) };
            cv.pxbox(w, &BoxStyle::new(fill, edge));
            cv.fill(r(if on { w.max.x - 9.0 } else { w.min.x + 3.0 }, w.min.y + 3.0, 6.0, 6.0), dot);
        }
        Kind::Pixel => {
            cv.pxbox(b, &BoxStyle::new(t.code_bg, line));
            if on {
                cv.fill(r(b.min.x + 4.0, b.min.y + 4.0, 8.0, 8.0), t.ember);
            }
        }
    }
}

/// a yes/no with its words, and a quieter line under them
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str, hint: &str) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let h = if hint.is_empty() { 24.0 } else { 40.0 };
    let (rect, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *on, label));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = resp.hovered();
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    switch(&mut cv, ui, &sk, r(rect.min.x, rect.min.y + 4.0, 16.0, 16.0), *on, hov);
    let x = rect.min.x + if sk.look.style.kind == Kind::Terminal { 30.0 } else { 26.0 };
    let g = galley(ui, label, &sk.faces.body, if hov { t.text_hi } else { t.text });
    text_mid(&mut cv, g, x, r(rect.min.x, rect.min.y + 2.0, rect.width(), 20.0));
    if !hint.is_empty() {
        let g = galley(ui, hint, &sk.faces.small, t.text_faint);
        text_mid(&mut cv, g, x, r(rect.min.x, rect.min.y + 22.0, rect.width(), 16.0));
    }
    paint(ui, cv);
    resp
}

/// a value between 0 and 1 drawn as a bar of the style (cells, dashes or a hairline); `value_text` is what it says on the right
pub fn slider(ui: &mut Ui, v: &mut f32, label: &str, value_text: &str, segments: i32) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click_and_drag());
    if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() || resp.dragged()) {
        let nv = ((p.x - rect.min.x) / rect.width().max(1.0)).clamp(0.0, 1.0);
        if (nv - *v).abs() > f32::EPSILON {
            *v = nv;
            resp.mark_changed();
        }
    }
    if resp.has_focus() {
        let step = 1.0 / segments.max(1) as f32;
        let (l, rr) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
        if l || rr {
            *v = (*v + if rr { step } else { -step }).clamp(0.0, 1.0);
            resp.mark_changed();
        }
    }
    resp.widget_info(|| WidgetInfo::slider(true, *v as f64, label));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = resp.hovered() || resp.dragged();
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let g = galley(ui, label, &sk.faces.body, t.text);
    text_mid(&mut cv, g, rect.min.x, r(rect.min.x, rect.min.y, rect.width(), 20.0));
    let g = galley(ui, value_text, &sk.faces.body, t.accent_text());
    text_right(&mut cv, g, r(rect.min.x, rect.min.y, rect.width(), 20.0));
    let bar = r(rect.min.x, rect.min.y + 24.0, rect.width(), 12.0);
    cv.gauge(bar, segments, *v, if hov { t.ember } else { t.red }, if hov { t.surface_hi } else { t.surface.lerp(t.border, 0.3) }, 2.0);
    if sk.look.style.kind == Kind::Modern {
        cv.fill(r(bar.min.x + (*v).clamp(0.0, 1.0) * (bar.width() - 4.0), bar.min.y, 4.0, bar.height()), if hov { t.text_hi } else { t.text });
    }
    if resp.has_focus() {
        cv.outline(rect.expand(2.0), t.ember, 1.0);
    }
    paint(ui, cv);
    resp
}

/// what a panel's header says: `// 01  TITLE  note ........ 3`, the grammar of eve.xcy.cx's panels
#[derive(Clone, Copy, Debug, Default)]
pub struct Head<'a> {
    /// the ordinal of the panel on its page
    pub n: Option<usize>,
    pub title: &'a str,
    /// what the title is about, in the warning colour
    pub note: &'a str,
    /// a count at the right edge
    pub count: Option<usize>,
    /// the colour of the mark and the wash; the page's own when `None`
    pub tint: Option<C>,
}

/// the header of a panel
pub fn head(ui: &mut Ui, h: Head) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let kind = sk.look.style.kind;
    let tint = h.tint.unwrap_or(t.red);
    let height = if kind == Kind::Pixel { 30.0 } else { 32.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let (x, y, w) = (rect.min.x, rect.min.y, rect.width());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    // the wash of the domain runs in from the left edge and is gone by the middle of the panel
    cv.wash_h(r(x - 14.0, y - 6.0, (w + 28.0) * 0.55, height + 6.0), tint.alpha(0.075), tint.alpha(0.0));
    let mid = r(x, y, w, height - 4.0);
    let mark = tint.alpha(0.75);
    let mut cx = x;
    let faint = t.text_faint;
    let slashes = galley(ui, "//", &sk.faces.small, mark);
    cx += text_mid(&mut cv, slashes, cx, mid) + 8.0;
    if let Some(n) = h.n {
        let g = galley(ui, &format!("{n:02}"), &sk.faces.small, faint);
        cx += text_mid(&mut cv, g, cx, mid) + 8.0;
    }
    let title =
        if kind == Kind::Pixel { galley(ui, h.title, &sk.faces.body, t.text) } else { spaced(ui, h.title, &sk.faces.micro, t.text_hi.lerp(t.text, 0.4), 2.0) };
    cx += text_mid(&mut cv, title, cx, mid) + 18.0;
    if !h.note.is_empty() {
        let g = galley(ui, h.note, &sk.faces.small, t.warn);
        text_mid(&mut cv, g, cx, mid);
    }
    if let Some(n) = h.count {
        let g = galley(ui, &n.to_string(), &sk.faces.small, faint);
        text_right(&mut cv, g, mid);
    }
    cv.fill(r(x, y + height - 3.0, w, 1.0), t.border.lerp(t.bg, 0.45));
    paint(ui, cv);
}

/// the mark that opens a group of settings
pub fn section(ui: &mut Ui, title: &str) {
    head(ui, Head { title, ..Head::default() });
}

/// a stat tile: a spaced label, one big figure in the colour of what it says, a line under it. The tile leans into that colour from its
/// top left corner, so a strip of them reads at a glance (green is a profit, red a loss).
pub fn kpi(ui: &mut Ui, size: Vec2, label: &str, value: &str, sub: &str, tone: Option<C>) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let fill = crate::backdrop::tile_plate(ui.ctx(), t.surface, t.panel);
    cv.fill(rect, fill);
    if let Some(c) = tone {
        cv.wash(rect, c.alpha(0.13), c.alpha(0.03), c.alpha(0.03), c.alpha(0.0));
        cv.fill(r(rect.min.x, rect.min.y, 2.0, rect.height()), c.alpha(0.55));
    }
    cv.outline(rect, t.border, 1.0);
    let (x, y) = (rect.min.x + 12.0, rect.min.y + 9.0);
    let l = spaced(ui, &format!(":: {label}"), &sk.faces.micro, t.text_faint, 1.6);
    text(&mut cv, l, x, y);
    let ink = tone.map_or(t.text_hi, |c| t.legible(c));
    let v = galley(ui, value, &sk.faces.value, ink);
    // a figure wider than its tile steps down to the body face rather than run over the edge
    let v = if v.size().x > rect.width() - 24.0 { galley(ui, value, &sk.faces.body, ink) } else { v };
    let vh = v.size().y.max(sk.faces.value.size);
    text(&mut cv, v, x, y + 17.0);
    if !sub.is_empty() {
        let g = galley(ui, sub, &sk.faces.small, t.text_dim);
        text(&mut cv, g, x, y + 17.0 + vh + 2.0);
    }
    paint(ui, cv);
    resp
}

/// a panel: the box things sit in, drawn behind them once their size is known
pub fn panel<R>(ui: &mut Ui, accent: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let pad = 14.0;
    let w = ui.available_width();
    let idx = ui.painter().add(Shape::Noop);
    let inner = Frame::new().inner_margin(Margin::same(pad as i8)).show(ui, |ui| {
        ui.set_min_width(w - 2.0 * pad);
        ui.set_max_width(w - 2.0 * pad);
        add(ui)
    });
    let rect = inner.response.rect;
    let k = if sk.look.style.kind == Kind::Modern { 0.35 } else { 1.0 };
    let edge = if accent { t.border.lerp(t.red, k) } else { t.border };
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    // glass while a backdrop is behind it, solid when there is none
    let plate = crate::backdrop::plate(ui.ctx(), t.panel, crate::backdrop::PANEL);
    cv.pxbox(rect, &BoxStyle::new(plate, edge).shadow(3.0));
    ui.painter().set(idx, cv.finish());
    inner.inner
}

/// a clickable tile: `on` is the chosen one. Draws the box and hands back the response and the ink for text on it.
pub fn tile(ui: &mut Ui, size: Vec2, on: bool, add: impl FnOnce(&mut Cv, Rect, C, &Skin, &Ui)) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = resp.hovered();
    let (fill, edge, ink) = match (on, hov) {
        (true, _) => lit(&sk.look),
        (_, true) => (t.surface_hi, t.red, t.text_hi),
        _ => (crate::backdrop::tile_plate(ui.ctx(), t.surface, t.panel), t.border, t.text),
    };
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    cv.pxbox(rect, &BoxStyle::new(fill, edge).bevel(true).shadow(if on { 0.0 } else { 2.0 }));
    add(&mut cv, rect, ink, &sk, ui);
    paint(ui, cv);
    resp
}

/// a compact choice (a pill of a row of them): a cell with a word in it, lit when it is the one chosen
pub fn cell(ui: &mut Ui, s: &str, on: bool, min_w: f32) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let g = galley(ui, s, &sk.faces.small, if on { t.text_hi } else { t.text_dim });
    let (rect, resp) = ui.allocate_exact_size(vec2((g.size().x + 16.0).max(min_w), 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, s));
    if ui.is_rect_visible(rect) {
        let hov = resp.hovered();
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        if on {
            cv.wash_v(rect, t.red.alpha(0.30), t.red.alpha(0.12));
        } else if hov {
            cv.fill(rect, t.red.alpha(0.07));
        }
        cv.outline(
            rect,
            if on {
                t.red
            } else if hov {
                t.red.alpha(0.6)
            } else {
                t.border.lerp(t.text_faint, 0.25)
            },
            1.0,
        );
        text_center(&mut cv, g, rect);
        ui.painter().add(cv.finish());
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// the small spaced caption at the left of a row of controls, `width` wide
pub fn caption(ui: &mut Ui, s: &str, width: f32) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let g = spaced(ui, s, &sk.faces.micro, t.text_faint, 1.6);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    text_mid(&mut cv, g, rect.min.x, rect);
    ui.painter().add(cv.finish());
}

/// a one-line field in a box; returns the text edit's response
pub fn field(ui: &mut Ui, id: Id, text_: &mut String, hint: &str, width: f32) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let inner = Rect::from_min_max(rect.min + vec2(10.0, 0.0), rect.max - vec2(10.0, 0.0));
    // the box goes behind the text: its place in the paint order is taken before the text edit paints
    let bg = ui.painter().add(Shape::Noop);
    let resp = ui
        .scope_builder(UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(Align::Center)), |ui| {
            ui.add(
                TextEdit::singleline(text_)
                    .id(id)
                    .frame(Frame::NONE)
                    .font(sk.faces.body.clone())
                    .text_color(col(t.text))
                    .hint_text(egui::RichText::new(hint).color(col(t.text_faint)).font(sk.faces.body.clone()))
                    .desired_width(inner.width())
                    .min_size(inner.size())
                    .align(egui::Align2::LEFT_CENTER)
                    .margin(Margin::ZERO),
            )
        })
        .inner;
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    cv.pxbox(rect, &BoxStyle::new(t.code_bg, if resp.has_focus() { t.red } else { t.border }));
    ui.painter().set(bg, cv.finish());
    resp
}

/// a box for text of many lines, `height` tall, that scrolls when the text outgrows it; returns the text edit's response
pub fn area(ui: &mut Ui, id: Id, text_: &mut String, hint: &str, height: f32) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let inner = rect.shrink2(vec2(10.0, 8.0));
    let bg = ui.painter().add(Shape::Noop);
    let resp = ui
        .scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(id.with("scroll"))
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(text_)
                            .id(id)
                            .frame(Frame::NONE)
                            .font(sk.faces.body.clone())
                            .text_color(col(t.text))
                            .hint_text(egui::RichText::new(hint).color(col(t.text_faint)).font(sk.faces.body.clone()))
                            .desired_width(inner.width())
                            .min_size(inner.size())
                            .margin(Margin::ZERO),
                    )
                })
                .inner
        })
        .inner;
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    cv.pxbox(rect, &BoxStyle::new(t.code_bg, if resp.has_focus() { t.red } else { t.border }));
    ui.painter().set(bg, cv.finish());
    resp
}

/// `[CODE]`: a short mark in the colour given
pub fn chip(ui: &mut Ui, text_: &str, c: C) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let g = label_galley(ui, &sk, text_, t.legible(c));
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 20.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        cv.pxbox(rect, &BoxStyle::new(t.surface, t.border.lerp(c, 0.5)).shadow(0.0));
        text_center(&mut cv, g, rect);
        paint(ui, cv);
    }
    resp
}

/// a mark you can press: a bordered word that leans into the page's colour under the pointer
pub fn chip_button(ui: &mut Ui, text_: &str) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let g = galley(ui, text_, &sk.faces.micro, t.text_dim);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 24.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, text_));
    if ui.is_rect_visible(rect) {
        let hov = resp.hovered();
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        if hov {
            cv.fill(rect, t.red.alpha(0.08));
        }
        cv.outline(rect, if hov { t.red.alpha(0.7) } else { t.border.lerp(t.text_faint, 0.25) }, 1.0);
        let g = galley(ui, text_, &sk.faces.micro, if hov { t.text_hi } else { t.text_dim });
        text_center(&mut cv, g, rect);
        paint(ui, cv);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// how wide [`nav_tab`] is: the code, and the name when there is room for it
pub fn nav_tab_width(ui: &Ui, code: &str, name: Option<&str>) -> f32 {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let c = spaced(ui, code, &sk.faces.small, t.text, 1.4).size().x;
    let n = name.map_or(0.0, |n| spaced(ui, n, &sk.faces.micro, t.text, 1.4).size().x + 8.0);
    (c + n + 26.0).max(52.0)
}

/// a tab of the module bar: its code, the name beside it when there is room, and the colour of its domain when it is the page in view
/// (a wash rising from a bar under it, the way the web app's armed tab is lit)
pub fn nav_tab(ui: &mut Ui, code: &str, name: Option<&str>, tone: C, on: bool) -> Response {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let width = nav_tab_width(ui, code, name);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, code));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = resp.hovered();
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    if on {
        cv.wash_v(r(rect.min.x, rect.min.y, rect.width(), rect.height()), tone.alpha(0.0), tone.alpha(0.2));
        cv.fill(r(rect.min.x, rect.max.y - 2.0, rect.width(), 2.0), tone);
    } else if hov {
        cv.wash_v(rect, tone.alpha(0.0), tone.alpha(0.09));
        cv.fill(r(rect.min.x, rect.max.y - 1.0, rect.width(), 1.0), tone.alpha(0.6));
    }
    let ink = if on {
        t.text_hi
    } else if hov {
        t.text
    } else {
        t.text_dim
    };
    let g = spaced(ui, code, &sk.faces.small, if on { tone.lerp(t.text_hi, 0.35) } else { ink }, 1.4);
    let mut x = rect.min.x + 13.0;
    x += text_mid(&mut cv, g, x, rect) + 8.0;
    if let Some(n) = name {
        let g = spaced(ui, n, &sk.faces.micro, if on { t.text } else { t.text_faint }, 1.4);
        text_mid(&mut cv, g, x, rect);
    }
    paint(ui, cv);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
