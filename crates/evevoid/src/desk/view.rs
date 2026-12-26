//! The pieces of the market desk, drawn the way the rest of the app is: whole pixels, the colours and type of the style in force.

use egui::{Rect, Sense, Ui, vec2};
use evo_core::format::{dur_long, isk, isk_full, num, pct, rate, units, vol};
use evo_esi::HistoryDay;
use evo_market::Fees;
use evo_sde::Type;
use evo_theme::C;
use evo_ui::Skin;
use evo_ui::cv::{Cv, r};
use evo_ui::widgets::{self, galley, label_galley, spaced, text, text_right};

use super::model::{self, Lane, ROWS, Side, Snap, Stats};

const ROW: f32 = 22.0;

fn some(x: f64) -> Option<f64> {
    Some(x)
}

/// an isk amount at the size of the room: to the cent while it is small, compact once it is big
fn money(x: f64) -> String {
    if x.abs() >= 1e7 { isk(some(x), 2) } else { isk_full(some(x)) }
}

fn put(ui: &Ui, cv: &mut Cv, s: &str, font: &egui::FontId, c: C, x: f32, y: f32) -> f32 {
    text(cv, galley(ui, s, font, c), x, y)
}

fn put_right(ui: &Ui, cv: &mut Cv, s: &str, font: &egui::FontId, c: C, rect: Rect) {
    text_right(cv, galley(ui, s, font, c), rect);
}

/// what the feed says about the book on screen: how old it is, when it is asked for again, and any trouble
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub fetched: Option<u64>,
    pub expires: Option<u64>,
    pub busy: bool,
    pub error: Option<String>,
    pub quiet_until: Option<u64>,
    pub truncated: bool,
}

/// the item, where it sits in the market tree, and how fresh the book is
pub fn header(ui: &mut Ui, ty: &Type, sde: &evo_sde::Sde, status: &Status, now: u64, hub: &str) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 76.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    // the page's own colour on the tag, the market tree in small spaced capitals after it
    let g = spaced(ui, "MKT", &sk.faces.micro, t.accent_text(), 2.0);
    let w = text(&mut cv, g, rect.min.x, rect.min.y + 2.0);
    cv.fill(r(rect.min.x + w + 8.0, rect.min.y + 2.0, 1.0, 12.0), t.border.lerp(t.text_faint, 0.4));
    let path = sde.group_path(ty.market_group).join("  ›  ");
    let g = spaced(ui, &path, &sk.faces.micro, t.text_faint, 1.2);
    text(&mut cv, g, rect.min.x + w + 18.0, rect.min.y + 2.0);
    put(ui, &mut cv, ty.name, &sk.faces.head, t.text, rect.min.x, rect.min.y + 22.0);
    let m3 = ty.volume.map_or(String::new(), |v| format!("  ·  {} m³", vol(Some(v))));
    put(ui, &mut cv, &format!("#{}{m3}  ·  {hub}", ty.id), &sk.faces.body, t.text_dim, rect.min.x, rect.min.y + 54.0);
    // the right side: how old the book is, or what is wrong
    let (line, c) = match status {
        Status { error: Some(e), .. } if status.fetched.is_none() => (clip(e, 80), t.err),
        Status { quiet_until: Some(q), .. } if *q > now => (format!("ESI asked for quiet  ·  {} left", dur_long((*q - now) as f64)), t.warn),
        Status { fetched: Some(f), expires, busy, error, .. } => {
            let mut s = format!("book {} old", dur_long(now.saturating_sub(*f) as f64));
            match (busy, expires) {
                (true, _) => s.push_str("  ·  refreshing"),
                (_, Some(e)) if *e > now => s.push_str(&format!("  ·  asked again in {}", dur_long((*e - now) as f64))),
                _ => {}
            }
            if error.is_some() {
                s.push_str("  ·  last refresh failed");
            }
            (s, if error.is_some() { t.warn } else { t.text_faint })
        }
        _ => ("asking ESI…".to_string(), t.text_faint),
    };
    put_right(ui, &mut cv, &line, &sk.faces.small, c, r(rect.min.x, rect.min.y, rect.width(), 18.0));
    if status.truncated {
        put_right(
            ui,
            &mut cv,
            "book longer than ten pages: the cheapest and dearest are all there",
            &sk.faces.small,
            t.warn,
            r(rect.min.x, rect.min.y + 20.0, rect.width(), 18.0),
        );
    }
    ui.painter().add(cv.finish());
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

pub fn kpis(ui: &mut Ui, s: &Snap) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let bid = t.legible(t.ok);
    let ask = t.legible(t.err);
    let side = |p: Option<f64>| p.map_or("—".to_string(), money);
    let change = s.change.map_or(String::new(), |c| format!("{}{:.2}% on the last day", if c >= 0.0 { "+" } else { "" }, c));
    let flip = match &s.trade {
        Some(tr) => (money(tr.net), format!("{} on {}", pct(some(tr.roi), 1), money(tr.bid)), if tr.net >= 0.0 { bid } else { ask }),
        None => ("—".into(), "needs both sides".into(), t.text_dim),
    };
    let flip = (flip.0, flip.1, s.trade.is_some().then_some(flip.2));
    let items: Vec<(String, String, String, Option<C>)> = vec![
        ("best ask".into(), side(s.best.sell), format!("{} units  ·  {} orders", num(some(s.asks.units())), num(some(s.asks.orders as f64))), Some(ask)),
        ("best bid".into(), side(s.best.buy), format!("{} units  ·  {} orders", num(some(s.bids.units())), num(some(s.bids.orders as f64))), Some(bid)),
        (
            "spread".into(),
            s.spread.map_or("—".into(), |x| pct(some(x), 2)),
            s.best.sell.zip(s.best.buy).map_or(String::new(), |(a, b)| format!("{} between", money(a - b))),
            Some(t.warn),
        ),
        ("middle".into(), side(s.mid), change, None),
        ("station trade".into(), flip.0, flip.1, flip.2),
    ];
    let per_row = if ui.available_width() >= 760.0 { 5 } else { 3 };
    let gap = 8.0;
    let w = ((ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32).floor();
    for row in items.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (l, v, sub, c) in row {
                widgets::kpi(ui, vec2(w, 84.0), l, v, &clip(sub, 34), *c);
            }
        });
    }
}

/// bids climbing to the left of the middle, asks to the right: how many units rest at or better than each price
pub fn depth_chart(ui: &mut Ui, s: &Snap) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let h = 210.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let Some((lo, hi)) = model::window(s) else {
        put(ui, &mut cv, "no orders to draw", &sk.faces.body, t.text_faint, rect.min.x, rect.min.y + 4.0);
        ui.painter().add(cv.finish());
        return;
    };
    let mid = s.mid.or(s.best.sell).or(s.best.buy).unwrap_or(lo);
    let plot = r(rect.min.x, rect.min.y, rect.width(), h - 22.0);
    let base = plot.max.y;
    let most = s.asks.units_to(hi, true).max(s.bids.units_to(lo, false));
    // a quiet grid: a line at each quarter of the deepest side
    for q in 1..=3 {
        let gy = (base - (plot.height() - 8.0) * q as f32 / 4.0).round();
        cv.fill(r(plot.min.x, gy, plot.width(), 1.0), t.border.alpha(0.55));
    }
    cv.fill(r(plot.min.x, base, plot.width(), 1.0), t.border.lerp(t.text_faint, 0.35));
    if most > 0.0 {
        let step = 2.0;
        let cols = (plot.width() / step).floor() as usize;
        let (bid, ask) = (t.legible(t.ok), t.legible(t.err));
        let mut prev: Option<(f32, C)> = None;
        for i in 0..cols {
            let x = plot.min.x + i as f32 * step;
            let price = lo + (i as f64 + 0.5) / cols as f64 * (hi - lo);
            let (units, c) = if price <= mid { (s.bids.units_to(price, false), bid) } else { (s.asks.units_to(price, true), ask) };
            let ph = ((units / most) as f32 * (plot.height() - 8.0)).round();
            if ph >= 1.0 {
                // each column leans from the colour of its side at the top into nothing at the floor
                cv.wash_v(r(x, base - ph, step, ph), c.alpha(0.46), c.alpha(0.04));
                cv.fill(r(x, base - ph, step, 1.0), c);
                // and the step to its neighbour is drawn too, so the outline is one unbroken line
                if let Some((py, pc)) = prev {
                    let (y0, y1) = ((base - ph).min(py), (base - ph).max(py));
                    if y1 - y0 > 1.0 && pc == c {
                        cv.fill(r(x, y0, 1.0, y1 - y0), c);
                    }
                }
                prev = Some((base - ph, c));
            } else {
                prev = None;
            }
        }
    }
    let mx = plot.min.x + ((mid - lo) / (hi - lo)) as f32 * plot.width();
    cv.fill(r(mx.round(), plot.min.y, 1.0, plot.height()), t.border.lerp(t.text_dim, 0.5));
    let f = &sk.faces.small;
    put(ui, &mut cv, &money(lo), f, t.text_faint, rect.min.x, base + 5.0);
    let g = galley(ui, &money(mid), f, t.text_dim);
    text(&mut cv, g.clone(), (mx - g.size().x / 2.0).clamp(rect.min.x, rect.max.x - g.size().x), base + 5.0);
    put_right(ui, &mut cv, &money(hi), f, t.text_faint, r(rect.min.x, base + 5.0, rect.width(), 16.0));
    put(ui, &mut cv, &format!("{} units", units(some(most))), f, t.text_faint, plot.min.x + 2.0, plot.min.y);
    ui.painter().add(cv.finish());
}

/// the last days as candles (low to high with the average marked), and what was traded under them
pub fn history_chart(ui: &mut Ui, days: &[HistoryDay]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let h = 210.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    if days.is_empty() {
        put(ui, &mut cv, "no trades in the last year here", &sk.faces.body, t.text_faint, rect.min.x, rect.min.y + 4.0);
        ui.painter().add(cv.finish());
        return;
    }
    let shown = &days[days.len().saturating_sub(90)..];
    let n = shown.len() as f32;
    let (vol_h, label_h) = (34.0, 20.0);
    let top = rect.min.y + 16.0;
    let ph = h - 16.0 - vol_h - label_h - 6.0;
    let lo = shown.iter().map(|d| d.lowest).fold(f64::MAX, f64::min);
    let hi = shown.iter().map(|d| d.highest).fold(f64::MIN, f64::max);
    let span = (hi - lo).max(hi.abs() * 1e-9).max(1e-9);
    let y = |v: f64| top + ((hi - v) / span) as f32 * ph;
    let slot = rect.width() / n;
    let bar = (slot * 0.62).floor().max(1.0);
    let most = shown.iter().map(|d| d.volume).max().unwrap_or(1).max(1) as f64;
    let vtop = top + ph + 8.0;
    let (bid, ask) = (t.legible(t.ok), t.legible(t.err));
    // a quiet grid: four lines through the price range
    for q in 0..4 {
        let gy = (top + ph * q as f32 / 3.0).round();
        cv.fill(r(rect.min.x, gy, rect.width(), 1.0), t.border.alpha(0.5));
    }
    for (i, d) in shown.iter().enumerate() {
        let cx = (rect.min.x + (i as f32 + 0.5) * slot).round();
        let last = i + 1 == shown.len();
        // the day's average against the one before it: up is the colour of a bid, down of an ask
        let before = if i > 0 { shown[i - 1].average } else { d.average };
        let up = d.average >= before;
        let c = if up { bid } else { ask };
        let (yh, yl) = (y(d.highest), y(d.lowest));
        cv.fill(r(cx, yh, 1.0, (yl - yh).max(1.0)), c.alpha(0.55));
        let (ya, yb) = (y(d.average), y(before));
        let (top_y, bot_y) = (ya.min(yb).round(), ya.max(yb).round());
        let body = r(cx - (bar / 2.0).floor(), top_y - if bot_y - top_y < 2.0 { 1.0 } else { 0.0 }, bar, (bot_y - top_y).max(2.0));
        cv.fill(body, c.alpha(if last { 1.0 } else { 0.85 }));
        if last {
            cv.outline(body.expand(1.0), t.text_hi, 1.0);
        }
        let vh = ((d.volume as f64 / most) as f32 * (vol_h - 2.0)).round().max(if d.volume > 0 { 1.0 } else { 0.0 });
        cv.wash_v(r(cx - (bar / 2.0).floor(), vtop + vol_h - vh, bar, vh), c.alpha(0.6), c.alpha(0.22));
    }
    let f = &sk.faces.small;
    put(ui, &mut cv, &format!("high {}", money(hi)), f, t.text_faint, rect.min.x, rect.min.y);
    put_right(ui, &mut cv, &format!("low {}", money(lo)), f, t.text_faint, r(rect.min.x, rect.min.y, rect.width(), 16.0));
    let (first, lastd) = (&shown[0].date, &shown[shown.len() - 1].date);
    put(ui, &mut cv, first, f, t.text_faint, rect.min.x, rect.max.y - 16.0);
    put_right(ui, &mut cv, lastd, f, t.text_faint, r(rect.min.x, rect.max.y - 16.0, rect.width(), 16.0));
    ui.painter().add(cv.finish());
}

pub fn stats_lines(ui: &mut Ui, st: &Stats) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let cells = [
        ("last day".to_string(), money(st.last)),
        ("7 days".into(), money(st.avg7)),
        ("30 days".into(), money(st.avg30)),
        ("30-day range".into(), format!("{} – {}", money(st.low30), money(st.high30))),
        ("units a day".into(), units(some(st.volume30.round()))),
    ];
    // the range is the widest figure: it gets more room
    let weights = [1.0, 1.0, 1.0, 1.7, 1.2];
    let total: f32 = weights.iter().sum();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let mut x = rect.min.x;
    for (i, (l, v)) in cells.iter().enumerate() {
        let g = label_galley(ui, &sk, l, t.text_faint);
        text(&mut cv, g, x, rect.min.y);
        put(ui, &mut cv, &clip(v, 22), &sk.faces.body, t.text, x, rect.min.y + 18.0);
        x += rect.width() * weights[i] / total;
    }
    ui.painter().add(cv.finish());
}

/// the top levels of one side: price, units and what it takes in isk to buy (or sell) down to that price, with a bar for how deep
pub fn book_side(ui: &mut Ui, side: &Side, asks: bool) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let c = if asks { t.legible(t.err) } else { t.legible(t.ok) };
    let rows = side.levels.len().min(ROWS);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW * (ROWS as f32 + 1.0)), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    let w = rect.width();
    // right edges of the three columns
    let cols = [w * 0.34, w * 0.62, w];
    let head = ["price", "units", "isk down to here"];
    for (i, h) in head.iter().enumerate() {
        let x0 = if i == 0 { 0.0 } else { cols[i - 1] };
        let g = label_galley(ui, &sk, h, t.text_faint);
        text_right(&mut cv, g, r(rect.min.x + x0, rect.min.y, cols[i] - x0 - 8.0, ROW));
    }
    cv.fill(r(rect.min.x, rect.min.y + ROW - 1.0, w, 1.0), t.border);
    if rows == 0 {
        put(ui, &mut cv, if asks { "nothing for sale here" } else { "no buy orders here" }, &sk.faces.body, t.text_faint, rect.min.x, rect.min.y + ROW + 4.0);
    }
    let most = side.levels.get(rows.saturating_sub(1)).map_or(1.0, |l| l.cum_units).max(1.0);
    for (i, l) in side.levels.iter().take(ROWS).enumerate() {
        let y = rect.min.y + ROW * (i as f32 + 1.0);
        let bar = ((l.cum_units / most) as f32 * w).round();
        if bar >= 2.0 {
            // a bar that leans into its colour as it grows, with a rule along its foot: how deep is read off the rule, and the figures stay clear
            cv.wash_h(r(rect.min.x, y + 1.0, bar, ROW - 2.0), c.alpha(0.03), c.alpha(0.20));
            cv.fill(r(rect.min.x, y + ROW - 3.0, bar, 2.0), c.alpha(0.75));
        }
        let cells = [(money(l.price), c), (num(some(l.units)), t.text), (money(l.cum_isk), t.text_dim)];
        for (k, (s, ink)) in cells.iter().enumerate() {
            let x0 = if k == 0 { 0.0 } else { cols[k - 1] };
            put_right(ui, &mut cv, s, &sk.faces.body, *ink, r(rect.min.x + x0, y, cols[k] - x0 - 8.0, ROW));
        }
    }
    ui.painter().add(cv.finish());
}

/// the same-station flip, line by line, so that every figure can be checked
pub fn trade_lines(ui: &mut Ui, s: &Snap, fees: &Fees) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let Some(tr) = &s.trade else {
        ui.label(egui::RichText::new("A flip needs a bid and an ask at this hub.").color(evo_ui::cv::col(t.text_dim)));
        return;
    };
    let lines: Vec<(String, String, C)> = vec![
        ("post a bid at".into(), money(tr.bid), t.legible(t.ok)),
        ("post an ask at".into(), money(tr.ask), t.legible(t.err)),
        ("sales tax".into(), rate(some(fees.sales)), t.text_dim),
        ("broker fee, each order".into(), rate(some(fees.broker)), t.text_dim),
        ("net per unit".into(), money(tr.net), if tr.net >= 0.0 { t.legible(t.ok) } else { t.legible(t.err) }),
        ("return on the isk laid out".into(), pct(some(tr.roi), 2), if tr.net >= 0.0 { t.legible(t.ok) } else { t.legible(t.err) }),
    ];
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW * lines.len() as f32 + 4.0), Sense::hover());
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    for (i, (l, v, c)) in lines.iter().enumerate() {
        let y = rect.min.y + ROW * i as f32;
        put(ui, &mut cv, l, &sk.faces.body, t.text_dim, rect.min.x, y);
        put_right(ui, &mut cv, v, &sk.faces.body, *c, r(rect.min.x, y, rect.width(), ROW));
    }
    ui.painter().add(cv.finish());
}

/// one line per hub: what it asks and what it bids for the item. Returns the hub clicked.
pub fn hub_rows(ui: &mut Ui, rows: &[HubRow], selected: usize) -> Option<usize> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW * (rows.len() as f32 + 1.0)), Sense::hover());
    let w = rect.width();
    let cols = [w * 0.30, w * 0.58, w * 0.86, w];
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    for (i, h) in ["hub", "buy from (ask)", "sell to (bid)", ""].iter().enumerate() {
        let x0 = if i == 0 { 0.0 } else { cols[i - 1] };
        let g = label_galley(ui, &sk, h, t.text_faint);
        if i == 0 {
            text(&mut cv, g, rect.min.x + 8.0, rect.min.y + 2.0);
        } else {
            text_right(&mut cv, g, r(rect.min.x + x0, rect.min.y, cols[i] - x0 - 8.0, ROW));
        }
    }
    cv.fill(r(rect.min.x, rect.min.y + ROW - 1.0, w, 1.0), t.border);
    ui.painter().add(cv.finish());
    let mut clicked = None;
    for (i, row) in rows.iter().enumerate() {
        let rr = r(rect.min.x, rect.min.y + ROW * (i as f32 + 1.0), w, ROW);
        let resp = ui.interact(rr, egui::Id::unique(("desk-hub", i)), Sense::click());
        if resp.clicked() {
            clicked = Some(i);
        }
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        if i == selected || resp.hovered() {
            cv.fill(rr, t.selection.alpha(if i == selected { 0.55 } else { 0.3 }));
        }
        if i == selected {
            cv.fill(r(rr.min.x, rr.min.y, 2.0, rr.height()), t.red);
        }
        put(ui, &mut cv, row.name, &sk.faces.body, if i == selected { t.text_hi } else { t.text }, rr.min.x + 8.0, rr.min.y + 1.0);
        let dim = row.note.is_some();
        let ink = |good: bool, c: C| {
            if dim {
                t.text_faint
            } else if good {
                t.legible(c)
            } else {
                t.text
            }
        };
        let ask = row.ask.map_or("—".to_string(), money);
        let bid = row.bid.map_or("—".to_string(), money);
        put_right(ui, &mut cv, &ask, &sk.faces.body, ink(row.best_ask, t.err), r(rr.min.x + cols[0], rr.min.y, cols[1] - cols[0] - 8.0, ROW));
        put_right(ui, &mut cv, &bid, &sk.faces.body, ink(row.best_bid, t.ok), r(rr.min.x + cols[1], rr.min.y, cols[2] - cols[1] - 8.0, ROW));
        let tag = row.note.clone().unwrap_or_else(|| match (row.best_ask, row.best_bid) {
            (true, true) => "both".into(),
            (true, false) => "cheapest".into(),
            (false, true) => "pays most".into(),
            _ => String::new(),
        });
        put_right(ui, &mut cv, &tag, &sk.faces.small, if dim { t.warn } else { t.text_faint }, r(rr.min.x + cols[2], rr.min.y, cols[3] - cols[2] - 8.0, ROW));
        ui.painter().add(cv.finish());
    }
    clicked
}

#[derive(Clone, Debug, PartialEq)]
pub struct HubRow {
    pub name: &'static str,
    pub ask: Option<f64>,
    pub bid: Option<f64>,
    pub best_ask: bool,
    pub best_bid: bool,
    /// still loading, or why it failed
    pub note: Option<String>,
}

/// the lanes between hubs that pay: units, isk laid out, net, and what ended the walk
pub fn lanes(ui: &mut Ui, lanes: &[Lane]) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    if lanes.is_empty() {
        ui.label(egui::RichText::new("No pair of hubs pays after tax once both books are walked.").color(evo_ui::cv::col(t.text_dim)));
        return;
    }
    let shown = &lanes[..lanes.len().min(6)];
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW * (shown.len() as f32 + 1.0)), Sense::hover());
    let w = rect.width();
    let cols = [w * 0.22, w * 0.36, w * 0.52, w * 0.68, w * 0.80, w];
    let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
    for (i, h) in ["lane", "units", "isk laid out", "net", "margin", "walk ended"].iter().enumerate() {
        let x0 = if i == 0 { 0.0 } else { cols[i - 1] };
        let g = label_galley(ui, &sk, h, t.text_faint);
        if i == 0 || i == 5 {
            text(&mut cv, g, rect.min.x + x0 + if i == 0 { 8.0 } else { 14.0 }, rect.min.y + 2.0);
        } else {
            text_right(&mut cv, g, r(rect.min.x + x0, rect.min.y, cols[i] - x0 - 8.0, ROW));
        }
    }
    cv.fill(r(rect.min.x, rect.min.y + ROW - 1.0, w, 1.0), t.border);
    for (i, l) in shown.iter().enumerate() {
        let y = rect.min.y + ROW * (i as f32 + 1.0);
        let name = format!("{} → {}", evo_sde::hubs::HUBS[l.from].hub, evo_sde::hubs::HUBS[l.to].hub);
        put(ui, &mut cv, &name, &sk.faces.body, t.text, rect.min.x + 8.0, y + 1.0);
        let why = match (l.walk.limit, l.walk.stop) {
            (evo_market::ArbLimit::Asks, _) => "every ask taken".to_string(),
            (evo_market::ArbLimit::Bids, _) => "every bid hit".to_string(),
            (_, Some(s)) => format!("next pair {} / {}", money(s.buy), money(s.sell)),
            _ => String::new(),
        };
        let cells = [
            (num(some(l.walk.qty)), t.text),
            (money(l.walk.capital), t.text_dim),
            (money(l.walk.net), t.legible(t.ok)),
            (pct(some(l.walk.net_pct), 1), t.legible(t.ok)),
        ];
        for (k, (s, c)) in cells.iter().enumerate() {
            let x0 = cols[k];
            put_right(ui, &mut cv, s, &sk.faces.body, *c, r(rect.min.x + x0, y, cols[k + 1] - x0 - 8.0, ROW));
        }
        put(ui, &mut cv, &clip(&why, 28), &sk.faces.small, t.text_faint, rect.min.x + cols[4] + 14.0, y + 3.0);
    }
    ui.painter().add(cv.finish());
}

/// a line of small print under a panel
pub fn note(ui: &mut Ui, s: &str) {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new(s).font(sk.faces.small.clone()).color(evo_ui::cv::col(t.text_faint))).wrap());
}

pub fn tab_button(ui: &mut Ui, label: &str, on: bool, enabled: bool) -> bool {
    widgets::button(ui, label, widgets::Tone::Ghost, on, enabled).clicked()
}
