//! The sortable table the desks share, drawn the way the rest of the app is: whole pixels, the colours and type of the style in force.

use egui::{Role, Sense, Ui, WidgetInfo, vec2};
use evo_theme::C;
use evo_ui::Skin;
use evo_ui::cv::{Cv, r};
use evo_ui::widgets::{galley, label_galley, text};

use super::{Dir, Order};

pub const ROW: f32 = 22.0;
/// a table shows this much of its rows and scrolls the rest, as the web's do
pub const TABLE_MAX: f32 = 420.0;

pub fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

/// one cell of a table: its text and its ink, and a gauge that runs behind the text's left (how far along something is, 0 to 1, in the
/// colour given)
pub struct Cell {
    pub text: String,
    pub ink: C,
    pub bar: Option<(f32, C)>,
}

impl Cell {
    pub fn new(text: impl Into<String>, ink: C) -> Cell {
        Cell { text: text.into(), ink, bar: None }
    }

    /// the same cell with a gauge in it
    #[must_use]
    pub fn with_bar(mut self, fraction: f32, color: C) -> Cell {
        self.bar = Some((fraction.clamp(0.0, 1.0), color));
        self
    }
}

/// how wide a gauge's track is at most, and how much of the cell is left to its figure
pub const GAUGE_MAX: f32 = 120.0;
const GAUGE_FIGURE: f32 = 44.0;

/// the track of a gauge and its fill, in whole pixels, for a cell that spans `cr`: the figure sits at the right edge, the gauge to its
/// left
pub fn gauge_rects(cr: egui::Rect, fraction: f32) -> (egui::Rect, egui::Rect) {
    let room = (cr.width() - 16.0 - GAUGE_FIGURE).clamp(0.0, GAUGE_MAX);
    let track = r(cr.min.x + 8.0, (cr.center().y - 3.0).round(), room.round(), 6.0);
    let fill = r(track.min.x, track.min.y, (track.width() * fraction.clamp(0.0, 1.0)).round(), 6.0);
    (track, fill)
}

/// a column: what it is called, where it ends (a share of the table's width), which way its text sits, and what it sorts by (none: it is
/// not a sort column)
pub struct Col<K> {
    pub label: &'static str,
    pub end: f32,
    pub right: bool,
    pub key: Option<K>,
}

/// the little triangle that says which way a column runs: up for A to Z and least first, down for the other way
fn arrow(cv: &mut Cv, x: f32, y: f32, dir: Dir, c: C) {
    for k in 0..3 {
        let (w, off) = (1.0 + 2.0 * k as f32, 2.0 - k as f32);
        let row = if dir == Dir::Up { k as f32 } else { 2.0 - k as f32 };
        cv.fill(r(x + off, y + row, w, 1.0), c);
    }
}

/// a table: the header (a press on a sortable column's name comes back as its key), and the rows, of which only those in view are drawn.
/// `tip` is what pointing at a row says.
pub fn table<K: Copy + PartialEq>(
    ui: &mut Ui,
    name: &'static str,
    cols: &[Col<K>],
    order: Order<K>,
    rows: usize,
    cell: &dyn Fn(usize, usize) -> Cell,
    tip: &dyn Fn(usize) -> Option<String>,
) -> Option<K> {
    table_of(ui, name, cols, order, rows, TABLE_MAX, cell, tip)
}

/// the same, showing `max_height` of its rows before it scrolls (a board of twenty shows all twenty)
#[allow(clippy::too_many_arguments, reason = "a table is its name, columns, order, size and two ways to read a row")]
pub fn table_of<K: Copy + PartialEq>(
    ui: &mut Ui,
    name: &'static str,
    cols: &[Col<K>],
    order: Order<K>,
    rows: usize,
    max_height: f32,
    cell: &dyn Fn(usize, usize) -> Cell,
    tip: &dyn Fn(usize) -> Option<String>,
) -> Option<K> {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        table_inside(ui, name, cols, order, rows, max_height, cell, tip)
    })
    .inner
}

#[allow(clippy::too_many_arguments, reason = "see table_of")]
fn table_inside<K: Copy + PartialEq>(
    ui: &mut Ui,
    name: &'static str,
    cols: &[Col<K>],
    order: Order<K>,
    rows: usize,
    max_height: f32,
    cell: &dyn Fn(usize, usize) -> Cell,
    tip: &dyn Fn(usize) -> Option<String>,
) -> Option<K> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let w = ui.available_width();
    let mut pressed = None;
    // the header
    let (head, _) = ui.allocate_exact_size(vec2(w, ROW), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    for (i, c) in cols.iter().enumerate() {
        let x0 = if i == 0 { 0.0 } else { cols[i - 1].end };
        let cell_rect = r(head.min.x + (w * x0).round(), head.min.y, (w * (c.end - x0)).round(), ROW);
        let dir = c.key.and_then(|k| order.dir_of(k));
        let mut resp = None;
        if c.key.is_some() {
            let rs = ui.interact(cell_rect, egui::Id::unique(("grid-th", name, i)), Sense::click());
            rs.widget_info(|| WidgetInfo::labeled(Role::Button, true, c.label));
            resp = Some(rs);
        }
        let hov = resp.as_ref().is_some_and(egui::Response::hovered);
        let ink = if dir.is_some() || hov { t.text_hi } else { t.text_faint };
        let g = label_galley(ui, &sk, c.label, ink);
        let inner = r(cell_rect.min.x + 8.0, cell_rect.min.y, cell_rect.width() - 16.0, ROW);
        let gw = g.size().x;
        let tx = if c.right { inner.max.x - gw - if dir.is_some() { 12.0 } else { 0.0 } } else { inner.min.x };
        text(&mut cv, g, tx.round(), cell_rect.min.y + 2.0);
        if let Some(d) = dir {
            arrow(&mut cv, (tx + gw + 6.0).round(), cell_rect.min.y + 8.0, d, t.red);
        }
        if let Some(rs) = resp {
            if rs.clicked() {
                pressed = c.key;
            }
            rs.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }
    cv.fill(r(head.min.x, head.min.y + ROW - 1.0, w, 1.0), t.border);
    ui.painter().add(cv.finish());

    // the rows: a window onto them, drawing only what is in it
    {
        egui::ScrollArea::vertical().id_salt(("grid-rows", name)).max_height(max_height).auto_shrink([false, true]).show_rows(ui, ROW, rows, |ui, range| {
            let inner_w = ui.available_width();
            let first = range.start;
            let (rect, _) = ui.allocate_exact_size(vec2(inner_w, ROW * range.len() as f32), Sense::hover());
            let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
            for (k, row) in range.enumerate() {
                let rr = r(rect.min.x, rect.min.y + ROW * k as f32, inner_w, ROW);
                if (first + k) % 2 == 1 {
                    cv.fill(rr, t.text.alpha(0.025));
                }
                for (i, c) in cols.iter().enumerate() {
                    let x0 = if i == 0 { 0.0 } else { cols[i - 1].end };
                    let cr = r(rr.min.x + (inner_w * x0).round(), rr.min.y, (inner_w * (c.end - x0)).round(), ROW);
                    let cell = cell(row, i);
                    if let Some((fraction, color)) = cell.bar {
                        let (track, fill) = gauge_rects(cr, fraction);
                        cv.fill(track, t.border.lerp(t.bg, 0.3));
                        cv.fill(fill, color);
                    }
                    let g = galley(ui, &clip(&cell.text, 60), &sk.faces.body, cell.ink);
                    if c.right {
                        let x = cr.max.x - 8.0 - g.size().x;
                        text(&mut cv, g, x.round(), cr.min.y + 1.0);
                    } else {
                        text(&mut cv, g, cr.min.x + 8.0, cr.min.y + 1.0);
                    }
                }
            }
            ui.painter().add(cv.finish());
            for (k, row) in (first..first + (rect.height() / ROW) as usize).enumerate() {
                if let Some(s) = tip(row) {
                    let rr = r(rect.min.x, rect.min.y + ROW * k as f32, inner_w, ROW);
                    ui.interact(rr, egui::Id::unique(("grid-row", name, row)), Sense::hover()).on_hover_text(s);
                }
            }
        });
    }
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gauge_fills_its_track_by_the_fraction_and_stays_on_whole_pixels() {
        let cell = r(100.0, 40.0, 300.0, 22.0);
        let (track, fill) = gauge_rects(cell, 0.5);
        assert_eq!((track.min.x, track.width(), track.height()), (108.0, 120.0, 6.0), "8 in from the left, no wider than the gauge's most");
        assert_eq!(track.min.y, 48.0, "centred on the row");
        assert_eq!((fill.min.x, fill.min.y, fill.width(), fill.height()), (track.min.x, track.min.y, 60.0, 6.0));
        assert_eq!(gauge_rects(cell, 0.0).1.width(), 0.0);
        assert_eq!(gauge_rects(cell, 1.0).1.width(), 120.0);
        assert_eq!(gauge_rects(cell, 7.0).1.width(), 120.0, "a fraction over one is a full gauge");
        assert_eq!(gauge_rects(cell, -1.0).1.width(), 0.0);
        assert_eq!(gauge_rects(cell, 0.333).1.width(), 40.0, "rounded to a pixel");
        // a narrow cell gives the figure its room first
        let (narrow, _) = gauge_rects(r(0.0, 0.0, 100.0, 22.0), 1.0);
        assert_eq!(narrow.width(), 40.0);
        let (none, _) = gauge_rects(r(0.0, 0.0, 50.0, 22.0), 1.0);
        assert_eq!(none.width(), 0.0, "no room for a gauge is no gauge");
    }

    #[test]
    fn a_cell_keeps_its_text_and_ink_and_a_gauge_is_held_between_none_and_full() {
        let c = Cell::new("42%", C::hex(0xffffff));
        assert!(c.bar.is_none());
        assert_eq!(c.text, "42%");
        let c = c.with_bar(2.5, C::hex(0xff0000));
        assert_eq!(c.bar, Some((1.0, C::hex(0xff0000))));
        assert_eq!(Cell::new("x", C::hex(0)).with_bar(-3.0, C::hex(0)).bar.map(|b| b.0), Some(0.0));
    }

    #[test]
    fn a_long_cell_is_cut_with_an_ellipsis_and_a_short_one_is_left() {
        assert_eq!(clip("abc", 3), "abc");
        assert_eq!(clip("abcd", 3), "ab…");
        assert_eq!(clip("", 3), "");
    }
}
