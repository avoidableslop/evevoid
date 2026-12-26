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

/// the mark that opens a group of settings
pub fn section(ui: &mut Ui, title: &str) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let (x, y, w) = (rect.min.x, rect.min.y, rect.width());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    match sk.look.style.kind {
        Kind::Terminal => {
            cv.fill(r(x, y + 12.0, 12.0, 1.0), t.dim);
            let g = galley(ui, title, &sk.faces.body, t.accent_text());
            let tw = text_mid(&mut cv, g, x + 20.0, r(x, y + 2.0, w, 20.0));
            cv.fill(r(x + 28.0 + tw, y + 12.0, (w - 28.0 - tw).max(0.0), 1.0), t.border);
        }
        Kind::Modern => {
            cv.fill(r(x, y + 9.0, 6.0, 6.0), t.red);
            let g = label_galley(ui, &sk, title, t.text);
            let tw = text_mid(&mut cv, g, x + 16.0, r(x, y + 2.0, w, 20.0));
            cv.fill(r(x + 26.0 + tw, y + 12.0, (w - 26.0 - tw).max(0.0), 1.0), t.border);
        }
        Kind::Pixel => {
            cv.fill(r(x, y + 7.0, 6.0, 6.0), t.red);
            let g = galley(ui, title, &sk.faces.body, t.text);
            text_mid(&mut cv, g, x + 14.0, r(x, y, w, 20.0));
            cv.fill(r(x, y + 24.0, w, 1.0), t.border);
        }
    }
    paint(ui, cv);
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
