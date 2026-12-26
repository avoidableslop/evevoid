//! The market desk: one item's book at the five trade hubs, read from ESI. `MKT TRITANIUM` opens it.
//!
//! What is on the page: the item and how old its book is; the five hubs as tabs; the best ask and bid, the spread, the middle and what a
//! same-station flip nets; the depth of the book and the last ninety days of its price; the first levels of each side; the flip line by
//! line; the five hubs side by side; and the lanes between them, found by walking one hub's asks against another's bids. Every figure is
//! eve's own arithmetic (`evo-market`), written the way the web page writes it (`evo-core::format`), and none of it is made up: a hub
//! whose book has not come yet says so, and one that failed says why.

pub mod feed;
pub mod model;
mod view;

use std::sync::Arc;

use egui::{RichText, Ui};
use evo_core::format::num;
use evo_esi::{Book, History, HistoryDay};
use evo_market::{DEFAULT_FEE_PROFILE, DepthLevel, Fees, fees_for};
use evo_sde::hubs::{HUBS, PLEX_TYPE_ID, Scope, book_scope};
use evo_sde::{Sde, Type};
use evo_ui::Skin;
use evo_ui::cv::col;
use evo_ui::widgets;

use feed::{Feed, Got};
use model::{Lane, Snap, Stats};
use view::{HubRow, Status};

/// what the landing page offers to open
const POPULAR: [&str; 8] = ["Tritanium", "Pyerite", "Isogen", "PLEX", "Large Skill Injector", "Compressed Veldspar", "Drake", "Hulk"];

/// one hub's book, worked out once when it arrives and kept until the next one does
struct HubData {
    book: Arc<Book>,
    history: Option<Arc<History>>,
    days: Vec<HistoryDay>,
    stats: Option<Stats>,
    snap: Snap,
    walk: (Vec<DepthLevel>, Vec<DepthLevel>),
}

#[derive(Default)]
struct Cache {
    type_id: u32,
    hubs: [Option<HubData>; 5],
    lanes: Vec<Lane>,
}

pub struct Desk {
    feed: Option<Feed>,
    fees: Fees,
    hub: usize,
    query: String,
    cache: Cache,
}

impl Desk {
    /// `feed` is where books come from; none is ESI itself, started when the page is first opened
    pub fn new(feed: Option<Feed>) -> Desk {
        Desk { feed, fees: fees_for(&DEFAULT_FEE_PROFILE), hub: 0, query: String::new(), cache: Cache::default() }
    }

    /// the hub on show, as an index into the five
    pub fn hub(&self) -> usize {
        self.hub
    }

    /// the page of `MKT <arg>`; returns the argument of the market page to open next, when something on it was clicked
    pub fn show(&mut self, ui: &mut Ui, arg: &str, animate: bool) -> Option<String> {
        let sde = Sde::get();
        let arg = arg.trim();
        if arg.is_empty() {
            return self.landing(ui, sde, None);
        }
        let Some(ty) = sde.resolve(arg).copied() else {
            return self.landing(ui, sde, Some(arg));
        };
        if !ty.marketable() {
            return self.not_traded(ui, &ty);
        }
        self.item(ui, sde, &ty, animate);
        None
    }

    fn landing(&mut self, ui: &mut Ui, sde: &Sde, missed: Option<&str>) -> Option<String> {
        let sk = Skin::get(ui.ctx());
        let t = sk.look.theme;
        let mut open = None;
        ui.spacing_mut().item_spacing.y = 12.0;
        widgets::panel(ui, true, |ui| {
            widgets::section(ui, "market desk");
            let line = match missed {
                Some(m) => format!("No item called {m:?}. Type a name, or pick one."),
                None => "Pick an item: its book at Jita, Amarr, Dodixie, Rens and Hek, read from ESI.".to_string(),
            };
            ui.label(RichText::new(line).color(col(if missed.is_some() { t.warn } else { t.text_dim })));
            ui.add_space(6.0);
            let id = egui::Id::unique("desk-search");
            let resp = widgets::field(ui, id, &mut self.query, "item name", 320.0);
            let hits: Vec<&Type> = if self.query.trim().is_empty() { Vec::new() } else { sde.search(&self.query, 12) };
            if resp.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && let Some(first) = hits.first()
            {
                open = Some(first.name.to_string());
            }
            ui.add_space(6.0);
            for ty in &hits {
                if widgets::button(ui, ty.name, widgets::Tone::Ghost, false, true).clicked() {
                    open = Some(ty.name.to_string());
                }
            }
        });
        if missed.is_none() || self.query.trim().is_empty() {
            widgets::panel(ui, false, |ui| {
                widgets::section(ui, "often looked at");
                ui.horizontal_wrapped(|ui| {
                    for name in POPULAR {
                        if widgets::button(ui, name, widgets::Tone::Plain, false, true).clicked() {
                            open = Some(name.to_string());
                        }
                    }
                });
            });
        }
        open
    }

    fn not_traded(&mut self, ui: &mut Ui, ty: &Type) -> Option<String> {
        let sk = Skin::get(ui.ctx());
        let t = sk.look.theme;
        widgets::panel(ui, true, |ui| {
            widgets::section(ui, ty.name);
            ui.label(RichText::new("This item is not sold on the market, so there is no book to read.").color(col(t.text_dim)));
        });
        None
    }

    fn item(&mut self, ui: &mut Ui, sde: &Sde, ty: &Type, animate: bool) {
        let ctx = ui.ctx().clone();
        let fees = self.fees;
        let plex = ty.id == PLEX_TYPE_ID;
        let used = if plex { 1 } else { HUBS.len() };
        if plex {
            self.hub = 0;
        }
        self.hub = self.hub.min(used - 1);
        if self.cache.type_id != ty.id {
            self.cache = Cache { type_id: ty.id, ..Cache::default() };
        }
        let feed = self.feed.get_or_insert_with(|| Feed::live(ctx.clone()));
        let now = feed.now();

        // ask for what is wanted (the feed does so only when there is something to ask) and take what it has
        let mut got: Vec<Got<Book>> = Vec::new();
        let mut changed = false;
        let mut notes: [Option<String>; 5] = Default::default();
        for i in 0..used {
            let scope = book_scope(ty.id, HUBS[i].region_id);
            let g = feed.book(scope.region_id, ty.id);
            let history = (i == self.hub).then(|| feed.history(scope.region_id, ty.id).data).flatten();
            match &g.data {
                Some(book) => {
                    let same = self.cache.hubs[i].as_ref().is_some_and(|h| Arc::ptr_eq(&h.book, book) && (i != self.hub || ptr_eq_opt(&h.history, &history)));
                    // the history is read for the hub on screen only; another hub's keeps what it had
                    let history = if i == self.hub { history } else { self.cache.hubs[i].as_ref().and_then(|h| h.history.clone()) };
                    if !same {
                        self.cache.hubs[i] = Some(build(book.clone(), history, book_scope(ty.id, HUBS[i].region_id), &fees));
                        changed = true;
                    }
                }
                None => {
                    notes[i] = Some(match (&g.error, g.busy) {
                        (Some(e), _) => short(e),
                        (None, _) => "loading…".into(),
                    });
                }
            }
            got.push(g);
        }
        if changed {
            let books: Vec<Option<(Vec<DepthLevel>, Vec<DepthLevel>)>> = (0..HUBS.len()).map(|i| self.cache.hubs[i].as_ref().map(|h| h.walk.clone())).collect();
            self.cache.lanes = if plex { Vec::new() } else { model::lanes(&books, &fees) };
        }

        let sel_got = &got[self.hub];
        let status = Status {
            fetched: sel_got.data.as_ref().map(|b| b.fetched),
            expires: sel_got.data.as_ref().map(|b| b.expires),
            busy: sel_got.busy,
            error: sel_got.error.clone(),
            quiet_until: feed.blocked_until(),
            truncated: sel_got.data.as_ref().is_some_and(|b| b.truncated),
        };
        let hub_name = if plex { "Global PLEX market".to_string() } else { format!("{} · {}", HUBS[self.hub].hub, HUBS[self.hub].region) };
        if animate {
            // wake for the next thing to ask, and once a second while the clock on the page is ticking
            let wake = feed.next_due().map(|d| d.saturating_sub(now).max(1)).unwrap_or(1).min(1);
            ctx.request_repaint_after(std::time::Duration::from_secs(wake));
        }

        ui.spacing_mut().item_spacing.y = 12.0;
        widgets::panel(ui, true, |ui| view::header(ui, ty, sde, &status, now, &hub_name));
        if !plex {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (i, h) in HUBS.iter().enumerate() {
                    if view::tab_button(ui, h.hub, i == self.hub, true) {
                        self.hub = i;
                    }
                }
            });
        }
        let Some(h) = self.cache.hubs[self.hub].as_ref() else {
            let sk = Skin::get(ui.ctx());
            let t = sk.look.theme;
            widgets::panel(ui, false, |ui| {
                let (text, c) = match &notes[self.hub] {
                    Some(n) if n != "loading…" => (format!("The book of {hub_name} did not come: {n}"), t.err),
                    _ => (format!("Asking ESI for the book of {hub_name}…"), t.text_dim),
                };
                ui.label(RichText::new(text).color(col(c)));
            });
            return;
        };
        widgets::panel(ui, false, |ui| view::kpis(ui, &h.snap));
        let wide = ui.available_width() >= 900.0;
        let (snap, days, stats) = (&h.snap, &h.days, h.stats);
        let charts = |ui: &mut Ui| {
            widgets::panel(ui, false, |ui| {
                widgets::section(ui, "depth");
                view::depth_chart(ui, snap);
            });
        };
        let history = |ui: &mut Ui| {
            widgets::panel(ui, false, |ui| {
                widgets::section(ui, "last 90 days");
                view::history_chart(ui, days);
                if let Some(st) = &stats {
                    view::stats_lines(ui, st);
                }
            });
        };
        if wide {
            ui.columns(2, |c| {
                charts(&mut c[0]);
                history(&mut c[1]);
            });
        } else {
            charts(ui);
            history(ui);
        }
        let book = |ui: &mut Ui| {
            widgets::panel(ui, false, |ui| {
                widgets::section(ui, "order book");
                let n = |s: &model::Side| num(Some(s.orders as f64));
                let more = |s: &model::Side| match s.levels.len().saturating_sub(model::ROWS) {
                    0 => String::new(),
                    1 => "  ·  1 more level".to_string(),
                    n => format!("  ·  {n} more levels"),
                };
                let side = |ui: &mut Ui, title: String, s: &model::Side, asks: bool| {
                    let sk = Skin::get(ui.ctx());
                    ui.label(RichText::new(title).font(sk.faces.small.clone()).color(col(sk.look.theme.text_dim)));
                    view::book_side(ui, s, asks);
                };
                if wide {
                    ui.columns(2, |c| {
                        side(&mut c[0], format!("asks  ·  {} orders{}", n(&snap.asks), more(&snap.asks)), &snap.asks, true);
                        side(&mut c[1], format!("bids  ·  {} orders{}", n(&snap.bids), more(&snap.bids)), &snap.bids, false);
                    });
                } else {
                    side(ui, format!("asks  ·  {} orders{}", n(&snap.asks), more(&snap.asks)), &snap.asks, true);
                    side(ui, format!("bids  ·  {} orders{}", n(&snap.bids), more(&snap.bids)), &snap.bids, false);
                }
                if plex {
                    view::note(ui, "PLEX trades on its own market, with no station: this is the whole book.");
                } else {
                    let scope = book_scope(ty.id, HUBS[self.hub].region_id);
                    view::note(ui, &scope_note(scope, h.book.orders.len(), snap.asks.orders + snap.bids.orders));
                }
            });
        };
        book(ui);
        let flip = |ui: &mut Ui| {
            widgets::panel(ui, false, |ui| {
                widgets::section(ui, "station trade");
                view::trade_lines(ui, snap, &fees);
                view::note(ui, "Fees of a maxed trader at neutral standings (Accounting V, Broker Relations V). Your own come with sign-in.");
            });
        };
        let mut picked = None;
        let hubs_panel = |ui: &mut Ui, picked: &mut Option<usize>| {
            widgets::panel(ui, false, |ui| {
                widgets::section(ui, "the five hubs");
                let rows = self.hub_rows(notes.clone());
                *picked = view::hub_rows(ui, &rows, self.hub);
            });
        };
        if plex {
            flip(ui);
        } else if wide {
            ui.columns(2, |c| {
                flip(&mut c[0]);
                hubs_panel(&mut c[1], &mut picked);
            });
        } else {
            flip(ui);
            hubs_panel(ui, &mut picked);
        }
        if !plex {
            widgets::panel(ui, false, |ui| {
                widgets::section(ui, "lanes between hubs");
                view::lanes(ui, &self.cache.lanes);
                view::note(
                    ui,
                    "Buy from one hub's asks, sell into another's bids, for as long as the next unit still pays after sales tax: both ends hit the book, so no broker fee. \
                     Before freight and the trip. Orders that can only be taken in lots (a minimum volume above one) are left out, so the depth is a floor.",
                );
            });
        }
        if let Some(i) = picked {
            self.hub = i;
        }
    }

    fn hub_rows(&self, notes: [Option<String>; 5]) -> Vec<HubRow> {
        let best_ask = self.cache.hubs.iter().flatten().filter_map(|h| h.snap.best.sell).fold(f64::INFINITY, f64::min);
        let best_bid = self.cache.hubs.iter().flatten().filter_map(|h| h.snap.best.buy).fold(0.0, f64::max);
        HUBS.iter()
            .enumerate()
            .map(|(i, hub)| {
                let s = self.cache.hubs[i].as_ref().map(|h| &h.snap);
                let (ask, bid) = (s.and_then(|s| s.best.sell), s.and_then(|s| s.best.buy));
                HubRow {
                    name: hub.hub,
                    ask,
                    bid,
                    best_ask: ask.is_some_and(|a| a == best_ask),
                    best_bid: bid.is_some_and(|b| b == best_bid),
                    note: if s.is_none() { notes[i].clone() } else { None },
                }
            })
            .collect()
    }
}

fn ptr_eq_opt<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => Arc::ptr_eq(x, y),
        _ => false,
    }
}

fn short(e: &str) -> String {
    if e.chars().count() <= 48 { e.to_string() } else { format!("{}…", e.chars().take(47).collect::<String>()) }
}

fn scope_note(scope: Scope, region_orders: usize, hub_orders: usize) -> String {
    match scope.station_id {
        Some(id) => {
            let name = Sde::get().station(u32::try_from(id).unwrap_or(0)).map_or_else(|| format!("station {id}"), |s| s.name.to_string());
            format!(
                "{name}: {} of the region's {} orders. Prices are the station's own, never the whole region's.",
                num(Some(hub_orders as f64)),
                num(Some(region_orders as f64))
            )
        }
        None => format!("The whole region: {} orders.", num(Some(region_orders as f64))),
    }
}

fn build(book: Arc<Book>, history: Option<Arc<History>>, scope: Scope, fees: &Fees) -> HubData {
    let days = history.as_ref().map(|h| model::ordered(&h.days)).unwrap_or_default();
    let average: Vec<f64> = days.iter().map(|d| d.average).collect();
    let snap = model::snap(&book.orders, scope.station_id, &average, *fees);
    let walk = model::walkable(&book.orders, scope.station_id);
    let stats = model::stats(&days);
    HubData { book, history, days, stats, snap, walk }
}
