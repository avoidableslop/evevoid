//! A look turned into egui: the style and visuals every built-in widget draws with, the fonts of the style, and the one `Skin` the
//! widgets of this crate read.

use std::sync::Arc;

use egui::{Color32, Context, CornerRadius, Id, Stroke, Style, TextStyle, Vec2, style::WidgetVisuals};
use evo_theme::Look;

use crate::cv::col;
use crate::fonts::{self, Faces};

/// what the widgets of this crate read: the look in force and the type that goes with it
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub look: Look,
    pub faces: Faces,
}

impl Skin {
    pub fn new(look: Look) -> Skin {
        let faces = fonts::faces(look.style.kind);
        Skin { look, faces }
    }

    /// the skin of this context; the default look when none was applied yet
    pub fn get(ctx: &Context) -> Arc<Skin> {
        if let Some(s) = ctx.data(|d| d.get_temp::<Arc<Skin>>(Id::NULL)) {
            return s;
        }
        apply(ctx, &Look::default());
        ctx.data(|d| d.get_temp::<Arc<Skin>>(Id::NULL)).expect("apply stores the skin")
    }
}

fn widget(bg: evo_theme::C, edge: evo_theme::C, fg: evo_theme::C) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: col(bg),
        weak_bg_fill: col(bg),
        bg_stroke: Stroke::new(1.0, col(edge)),
        corner_radius: CornerRadius::ZERO,
        fg_stroke: Stroke::new(1.0, col(fg)),
        expansion: 0.0,
    }
}

/// the style egui's own widgets (text fields, scroll bars, menus) are drawn with
pub fn style_for(look: &Look, faces: &Faces) -> Style {
    let t = &look.theme;
    let mut s = Style::default();
    let v = &mut s.visuals;
    v.dark_mode = !look.light;
    v.override_text_color = None;
    v.panel_fill = col(t.bg);
    v.window_fill = col(t.panel);
    v.window_stroke = Stroke::new(1.0, col(t.border));
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_shadow = egui::epaint::Shadow::NONE;
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.extreme_bg_color = col(t.code_bg.alpha(1.0));
    v.faint_bg_color = col(t.surface.alpha(1.0));
    v.hyperlink_color = col(t.accent_text());
    v.warn_fg_color = col(t.warn);
    v.error_fg_color = col(t.err);
    v.selection.bg_fill = col(t.selection.alpha(1.0));
    v.selection.stroke = Stroke::new(1.0, col(t.red));
    v.text_cursor.stroke = Stroke::new(2.0, col(t.ember));
    v.widgets.noninteractive = widget(t.panel, t.border, t.text);
    v.widgets.inactive = widget(t.surface.alpha(1.0), t.border, t.text);
    v.widgets.hovered = widget(t.surface_hi.alpha(1.0), t.red, t.text_hi);
    v.widgets.active = widget(t.selection.alpha(1.0), t.red, t.text_hi);
    v.widgets.open = widget(t.surface_hi.alpha(1.0), t.border, t.text);
    // every glyph on a whole pixel, in every style: Tiny5 is drawn on its grid and would blur otherwise, and the other faces come out crisper
    // for it (the cost is spacing a hair less even, which at these sizes does not show)
    v.text_options.subpixel_binning = false;
    s.spacing.item_spacing = Vec2::new(8.0, 8.0);
    s.spacing.button_padding = Vec2::new(12.0, 6.0);
    s.spacing.interact_size = Vec2::new(40.0, 28.0);
    s.spacing.scroll.floating = true;
    s.animation_time = look.dur(120.0) / 1000.0;
    s.text_styles = [
        (TextStyle::Small, faces.small.clone()),
        (TextStyle::Body, faces.body.clone()),
        (TextStyle::Button, faces.body.clone()),
        (TextStyle::Heading, faces.head.clone()),
        (TextStyle::Monospace, faces.mono.clone()),
    ]
    .into();
    s
}

/// puts a look on the context: fonts once, then style, visuals and skin whenever the look changes
pub fn apply(ctx: &Context, look: &Look) {
    let first = ctx.data(|d| d.get_temp::<Arc<Skin>>(Id::NULL)).is_none();
    if first {
        fonts::install(ctx);
        // nothing is anti-aliased: boxes are rectangles on whole physical pixels, so edges need no feathering
        ctx.tessellation_options_mut(|o| {
            o.feathering = false;
            o.round_rects_to_pixels = true;
            o.round_text_to_pixels = true;
            o.round_line_segments_to_pixels = true;
        });
    } else if ctx.data(|d| d.get_temp::<Arc<Skin>>(Id::NULL)).is_some_and(|s| s.look == *look) {
        return;
    }
    let skin = Skin::new(look.clone());
    let style = Arc::new(style_for(look, &skin.faces));
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(if look.light { egui::Theme::Light } else { egui::Theme::Dark });
    ctx.data_mut(|d| d.insert_temp(Id::NULL, Arc::new(skin)));
    ctx.request_repaint();
}

/// the colour egui clears the window to
pub fn clear_color(look: &Look) -> Color32 {
    col(look.theme.bg)
}
