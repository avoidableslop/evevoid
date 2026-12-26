//! The settings page for the look: the same choices as xcysh's settings → look and → color, in the same order. A style (three), a theme
//! (fifteen), dark or light, an accent of your own, and the sliders. Every tile is drawn in the thing it names, so the page is its own
//! preview: the style cards are drawn in their styles and the theme swatches in their colours.

use egui::{Id, Response, Sense, Ui, vec2};
use evo_theme::backdrop::{self, Mode};
use evo_theme::theme::parse_hex;
use evo_theme::{C, Kind, Look, PRESETS, Settings};

use crate::cv::{BoxStyle, Cv, r};
use crate::skin::Skin;
use crate::widgets::{self, Tone, galley, text, text_mid};

/// what a pass over the page changed
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// a choice of the look was edited
    pub edited: bool,
    /// the follow-oxcyde switch was flipped (its new value is the one in the argument)
    pub follow_toggled: bool,
    /// the background switch was flipped (its new value is the one in the argument)
    pub background_toggled: bool,
}

/// what the page needs to know of the animated background, and where it is switched
pub struct Background<'a> {
    pub on: &'a mut bool,
    /// seconds on the clock of the window: the previews move with it
    pub secs: f64,
    /// the previews hold still: a picture is being taken, and nothing may move
    pub frozen: bool,
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// a card showing what one style looks like, in that style, with the colours in force
fn style_card(ui: &mut Ui, size: egui::Vec2, kind: Kind, current: &Settings, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, kind.id()));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let pv = crate::vivid::lit(&Look::build(&Settings { kind, ..current.clone() }, None));
    let faces = crate::fonts::faces(kind);
    let t = pv.theme;
    let ppp = ui.ctx().pixels_per_point();
    let mut cv = Cv::new(&pv, ppp);
    // the card itself, marked when chosen, in the style it shows
    let edge = if selected {
        t.red
    } else if resp.hovered() {
        t.ember
    } else {
        t.border
    };
    cv.pxbox(rect, &BoxStyle::new(t.panel, edge).shadow(3.0));
    let inner = rect.shrink(12.0);
    // a miniature of a screen: a heading, a bar, a switch and a button
    let g = if kind == Kind::Modern {
        let mut job = egui::text::LayoutJob::simple_singleline(kind.id().to_uppercase(), faces.label.clone(), crate::cv::col(t.text));
        job.sections[0].format.extra_letter_spacing = 1.0;
        ui.painter().layout_job(job)
    } else {
        galley(ui, kind.id(), &faces.body, t.text)
    };
    cv.fill(r(inner.min.x, inner.min.y + 6.0, 6.0, 6.0), t.red);
    text_mid(&mut cv, g, inner.min.x + 14.0, r(inner.min.x, inner.min.y, inner.width(), 18.0));
    cv.fill(r(inner.min.x, inner.min.y + 24.0, inner.width(), 1.0), t.border);
    cv.gauge(r(inner.min.x, inner.min.y + 34.0, inner.width(), 8.0), 12, 0.62, t.red, t.surface.lerp(t.border, 0.3), 2.0);
    let b = r(inner.min.x, inner.min.y + 52.0, 56.0, 22.0);
    let (fill, edge, ink) = widgets::lit(&pv);
    cv.pxbox(b, &BoxStyle::new(fill, edge).bevel(true).shadow(if kind == Kind::Pixel { 2.0 } else { 0.0 }));
    let g = galley(ui, "OK", &faces.body, ink);
    widgets::text_center(&mut cv, g, b);
    let g = galley(ui, kind.about(), &faces.small, t.text_dim);
    text(&mut cv, g, inner.min.x, inner.max.y - 14.0);
    ui.painter().add(cv.finish());
    resp
}

/// a swatch: one theme's own colours, so a theme is chosen by looking at it
fn swatch(ui: &mut Ui, size: egui::Vec2, id: &str, current: &Settings, selected: bool) -> Response {
    let sk = Skin::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, id));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let pv = crate::vivid::lit(&Look::build(
        &Settings { palette: id.to_string(), accent: None, colors: Default::default(), high_contrast: false, ..current.clone() },
        None,
    ));
    let t = pv.theme;
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let here = sk.look.theme;
    let edge = if selected {
        here.red
    } else if resp.hovered() {
        here.ember
    } else {
        here.border
    };
    cv.pxbox(rect, &BoxStyle::new(t.bg, edge).shadow(0.0));
    let band = r(rect.min.x + 6.0, rect.min.y + 6.0, rect.width() - 12.0, 22.0);
    cv.fill(band, t.panel);
    let q = band.width() / 4.0;
    for (i, c) in [t.red, t.two, t.blood, t.err].into_iter().enumerate() {
        cv.fill(r(band.min.x + 4.0 + i as f32 * (q - 1.0), band.min.y + 4.0, q - 6.0, band.height() - 8.0), c);
    }
    let g = galley(ui, &capital(id), &sk.faces.small, if selected { t.accent_text() } else { t.text });
    text_mid(&mut cv, g, rect.min.x + 8.0, r(rect.min.x, rect.max.y - 24.0, rect.width(), 20.0));
    ui.painter().add(cv.finish());
    resp
}

/// a window onto what one style puts behind its panels, drawn in that style with the theme in force
fn scene_card(ui: &mut Ui, size: egui::Vec2, kind: Kind, current: &Settings, mode: Mode, secs: f64, selected: bool) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{} background", kind.id())));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let pv = crate::vivid::lit(&Look::build(&Settings { kind, ..current.clone() }, None));
    let t = pv.theme;
    let faces = crate::fonts::faces(kind);
    let here = Skin::get(ui.ctx()).look.theme;
    let mut cv = Cv::new(&pv, ui.ctx().pixels_per_point());
    cv.pxbox(rect, &BoxStyle::new(t.bg, if selected { here.red } else { here.border }).shadow(0.0));
    ui.painter().add(cv.finish());
    let inner = rect.shrink(3.0);
    let tick = if mode == Mode::Live { backdrop::tick_at(secs, current.anim_speed) } else { backdrop::still_tick() };
    crate::backdrop::tile(ui.painter(), inner, &pv, tick);
    let mut cv = Cv::new(&pv, ui.ctx().pixels_per_point());
    let g = galley(ui, kind.id(), &faces.small, if selected { t.accent_text() } else { t.text_dim });
    let label = r(inner.min.x + 6.0, inner.max.y - 22.0, g.size().x + 14.0, 18.0);
    cv.fill(label, t.panel);
    text_mid(&mut cv, g, label.min.x + 7.0, label);
    ui.painter().add(cv.finish());
}

fn grid<'a>(ui: &mut Ui, n: usize, columns: usize, cell_h: f32, mut item: impl FnMut(&mut Ui, usize, egui::Vec2) + 'a) {
    let gap = 8.0;
    let w = (ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32;
    let w = w.floor().max(60.0);
    for row in 0..n.div_ceil(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for col in 0..columns {
                let i = row * columns + col;
                if i < n {
                    item(ui, i, vec2(w, cell_h));
                }
            }
        });
    }
}

/// the whole page. `follow` is `Some` when oxcyde has written a look: the person can follow it or keep their own.
/// `hex` is the buffer of the accent field, which the caller keeps between frames.
pub fn show(ui: &mut Ui, s: &mut Settings, follow: Option<&mut bool>, bg: Background, hex: &mut String) -> Outcome {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let mut out = Outcome::default();
    let gap = 12.0;
    ui.spacing_mut().item_spacing.y = gap;

    if let Some(f) = follow {
        widgets::panel(ui, false, |ui| {
            widgets::section(ui, "oxcyde");
            let mut on = *f;
            let hint = if on {
                "the look comes from ~/.config/xcywm/style.json, as xcysh writes it; picking something here keeps your own instead"
            } else {
                "evevoid keeps its own look in ~/.config/evevoid/look.json"
            };
            if widgets::toggle(ui, &mut on, "Follow oxcyde's look", hint).changed() {
                *f = on;
                out.follow_toggled = true;
            }
        });
    }

    widgets::panel(ui, false, |ui| {
        widgets::section(ui, "style");
        let n = Kind::ALL.len();
        grid(ui, n, n, 118.0, |ui, i, size| {
            let k = Kind::ALL[i];
            if style_card(ui, size, k, s, s.kind == k).clicked() && s.kind != k {
                s.kind = k;
                out.edited = true;
            }
        });
    });

    widgets::panel(ui, false, |ui| {
        widgets::section(ui, "theme");
        grid(ui, PRESETS.len(), 5, 62.0, |ui, i, size| {
            let p = &PRESETS[i];
            let selected = s.accent.is_none() && s.palette == p.id;
            if swatch(ui, size, p.id, s, selected).clicked() && !selected {
                s.palette = p.id.to_string();
                s.accent = None;
                hex.clear();
                out.edited = true;
            }
        });
        ui.horizontal(|ui| {
            for (name, light) in [("Dark", false), ("Light", true)] {
                let on = s.light.unwrap_or(false) == light;
                if widgets::button(ui, name, Tone::Plain, on, true).clicked() && !on {
                    s.light = Some(light);
                    out.edited = true;
                }
            }
            ui.add_space(12.0);
            let mut buf = if hex.is_empty() { s.accent.map(|a| format!("#{a:06x}")).unwrap_or_default() } else { hex.clone() };
            let resp = widgets::field(ui, Id::unique("accent-hex"), &mut buf, "own accent #rrggbb", 180.0);
            if resp.changed() {
                *hex = buf.clone();
                if let Some(a) = parse_hex(&buf) {
                    s.accent = Some(a);
                    out.edited = true;
                }
            }
            if s.accent.is_some() && widgets::button(ui, "Use the theme's", Tone::Ghost, false, true).clicked() {
                s.accent = None;
                hex.clear();
                out.edited = true;
            }
            if let Some(a) = s.accent {
                let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
                cv.pxbox(rect, &BoxStyle::new(C::hex(a), t.border));
                ui.painter().add(cv.finish());
            }
        });
    });

    widgets::panel(ui, false, |ui| {
        widgets::section(ui, "tones");
        let mut v = s.tint;
        let text_v = format!("{:.0} %", v * 100.0);
        if widgets::slider(ui, &mut v, "Accent tint", &text_v, 12).changed() {
            s.tint = v;
            out.edited = true;
        }
        let mut v = s.lift;
        let text_v = format!("{:.0} %", v * 100.0);
        if widgets::slider(ui, &mut v, "Panel brightness", &text_v, 12).changed() {
            s.lift = v;
            out.edited = true;
        }
        for (label, hint, get, set) in [
            ("High contrast", "text at least 10:1, borders 3:1, over any theme", s.high_contrast, 0),
            ("Readability guard", "keeps the quieter text at 6:1 and 4.5:1", s.readability_guard, 1),
            ("Animations", "panels fade and slide; off stops them", s.animations && !s.reduce_motion, 2),
        ] {
            let mut on = get;
            if widgets::toggle(ui, &mut on, label, hint).changed() {
                match set {
                    0 => s.high_contrast = on,
                    1 => s.readability_guard = on,
                    _ => {
                        s.animations = on;
                        s.reduce_motion = !on;
                    }
                }
                out.edited = true;
            }
        }
    });

    widgets::panel(ui, false, |ui| {
        widgets::section(ui, "background");
        let mode = Mode::resolve(*bg.on, s);
        let hint = match (mode, *bg.on) {
            (Mode::Live, _) => "a slow field of drifting glyphs behind the glass panels, as on eve.xcy.cx; it stops while the window is not in focus",
            (Mode::Still, _) => "standing still: animations are off, so the field is one frame",
            (Mode::Off, true) => "off for now: oxcyde's lite look draws no background",
            (Mode::Off, false) => "off: nothing is drawn, and nothing wakes the window",
        };
        let mut on = *bg.on;
        if widgets::toggle(ui, &mut on, "Animated background", hint).changed() {
            *bg.on = on;
            out.background_toggled = true;
        }
        grid(ui, Kind::ALL.len(), Kind::ALL.len(), 118.0, |ui, i, size| {
            let k = Kind::ALL[i];
            // an off or frozen backdrop is shown as the frame it would stand on
            let shown = if mode == Mode::Off || bg.frozen { Mode::Still } else { mode };
            scene_card(ui, size, k, s, shown, bg.secs, s.kind == k && mode != Mode::Off);
        });
        if mode == Mode::Live && !bg.frozen {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(backdrop::next_in(bg.secs, s.anim_speed).max(0.001)));
        }
    });
    out
}
