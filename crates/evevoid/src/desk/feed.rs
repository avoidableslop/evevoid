//! Books and histories out of ESI without a frame ever waiting for one. A page asks for what it wants every frame; the feed starts the
//! request when there is none, when the answer has gone stale, or when a failure may be tried again, and hands back what it has: the last
//! good answer (kept while a newer one is on its way, and after a failed refresh), or the reason there is none. The window is woken when an
//! answer lands.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use std::time::{SystemTime, UNIX_EPOCH};

use evo_esi::{Book, Error, Esi, FwStat, FwSystem, History, Incursion, IndustrySystems, Listing, Prices, Ureq};

fn wall() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// a region and a type
pub type Key = (u32, u32);

/// a failed request is tried again after this long, unless ESI named a time itself
const RETRY: u64 = 30;
/// at most this many requests are out at once, as eve's own industry pages ask in batches of six: a job of twenty materials asks for twenty
/// books, and ESI is not a place to throw twenty requests at in one breath
const OUT: usize = 6;

struct Entry<T> {
    data: Option<Arc<T>>,
    /// why the last request failed, and when to ask again
    error: Option<(String, u64)>,
    busy: bool,
}

impl<T> Default for Entry<T> {
    fn default() -> Self {
        Entry { data: None, error: None, busy: false }
    }
}

type Map<T> = Arc<Mutex<HashMap<Key, Entry<T>>>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// when an entry wants asking again: its retry time after a failure, its expiry otherwise, never while a request is out
fn due_at<T>(e: &Entry<T>, expires: impl Fn(&T) -> u64) -> Option<u64> {
    if e.busy {
        None
    } else if let Some((_, retry)) = &e.error {
        Some(*retry)
    } else {
        e.data.as_ref().map(|d| expires(d))
    }
}

/// what the feed has for one request
pub struct Got<T> {
    pub data: Option<Arc<T>>,
    /// the last request failed (the data, if any, is older than it should be)
    pub error: Option<String>,
    /// a request is on its way
    pub busy: bool,
}

/// a handle on the feed: a clone shares everything (the answers, the requests out, the limit), so that every desk asks one ESI
#[derive(Clone)]
pub struct Feed {
    esi: Arc<Esi>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
    /// woken when an answer lands; none in a test
    wake: Option<egui::Context>,
    /// run the request in the caller (pictures and tests, which have nothing to wait for)
    inline: bool,
    /// requests on their way, over all of the maps
    out: Arc<AtomicUsize>,
    books: Map<Book>,
    histories: Map<History>,
    /// the two answers of ESI that are one for the whole game, kept under the key `(0, 0)`
    prices: Map<Prices>,
    systems: Map<IndustrySystems>,
    /// the war room's three, likewise one answer each for the whole game
    incursions: Map<Listing<Incursion>>,
    fw_systems: Map<Listing<FwSystem>>,
    fw_stats: Map<Listing<FwStat>>,
}

impl Feed {
    fn make(esi: Arc<Esi>, now: Arc<dyn Fn() -> u64 + Send + Sync>, wake: Option<egui::Context>, inline: bool) -> Feed {
        Feed {
            esi,
            now,
            wake,
            inline,
            out: Arc::default(),
            books: Map::default(),
            histories: Map::default(),
            prices: Map::default(),
            systems: Map::default(),
            incursions: Map::default(),
            fw_systems: Map::default(),
            fw_stats: Map::default(),
        }
    }

    /// requests run on threads of their own and wake `ctx` when they land
    pub fn new(esi: Arc<Esi>, now: impl Fn() -> u64 + Send + Sync + 'static, ctx: egui::Context) -> Feed {
        Feed::make(esi, Arc::new(now), Some(ctx), false)
    }

    /// every request is answered before the call returns
    pub fn inline(esi: Arc<Esi>, now: impl Fn() -> u64 + Send + Sync + 'static) -> Feed {
        Feed::make(esi, Arc::new(now), None, true)
    }

    /// CCP's ESI over the network. `EVEVOID_ESI_BASE` names another server with the same routes (a mirror on the loopback, say), which is
    /// how the window is tried where ESI cannot be reached.
    pub fn live(ctx: egui::Context) -> Feed {
        let esi = match std::env::var("EVEVOID_ESI_BASE") {
            Ok(base) if !base.trim().is_empty() => Esi::new(base.trim(), Box::new(Ureq::new()), Box::new(wall)),
            _ => Esi::live(),
        };
        Feed::new(Arc::new(esi), wall, ctx)
    }

    pub fn now(&self) -> u64 {
        (self.now)()
    }

    pub fn book(&self, region: u32, type_id: u32) -> Got<Book> {
        self.want(&self.books, (region, type_id), |b| b.expires, move |esi| esi.market_book(region, type_id))
    }

    pub fn history(&self, region: u32, type_id: u32) -> Got<History> {
        self.want(&self.histories, (region, type_id), |h| h.expires, move |esi| esi.market_history(region, type_id))
    }

    /// ESI's published prices of every type (adjusted and average); one answer for the whole game
    pub fn prices(&self) -> Got<Prices> {
        self.want(&self.prices, (0, 0), |p| p.expires, |esi| esi.market_prices())
    }

    /// the cost index of each activity in each system; one answer for the whole game
    pub fn systems(&self) -> Got<IndustrySystems> {
        self.want(&self.systems, (0, 0), |s| s.expires, |esi| esi.industry_systems())
    }

    /// the incursions on the board right now
    pub fn incursions(&self) -> Got<Listing<Incursion>> {
        self.want(&self.incursions, (0, 0), |l| l.expires, |esi| esi.incursions())
    }

    /// every system of the four militias' war: who holds it and how far its capture has gone
    pub fn fw_systems(&self) -> Got<Listing<FwSystem>> {
        self.want(&self.fw_systems, (0, 0), |l| l.expires, |esi| esi.fw_systems())
    }

    /// each militia's tally: pilots, systems held, last week's kills and victory points
    pub fn fw_stats(&self) -> Got<Listing<FwStat>> {
        self.want(&self.fw_stats, (0, 0), |l| l.expires, |esi| esi.fw_stats())
    }

    fn want<T: Send + Sync + 'static>(
        &self,
        map: &Map<T>,
        key: Key,
        expires: impl Fn(&T) -> u64,
        fetch: impl FnOnce(&Esi) -> Result<T, Error> + Send + 'static,
    ) -> Got<T> {
        let now = self.now();
        let due = {
            let mut m = lock(map);
            let e = m.entry(key).or_default();
            let due = !e.busy
                && match (&e.data, &e.error) {
                    (_, Some((_, retry))) => now >= *retry,
                    (Some(d), None) => now >= expires(d),
                    (None, None) => true,
                };
            // over the limit it waits, not busy and not failed: the next answer to land wakes the window, and it asks again then
            let due = due && (self.inline || self.out.load(Ordering::SeqCst) < OUT);
            if due {
                self.out.fetch_add(1, Ordering::SeqCst);
            }
            e.busy |= due;
            due
        };
        if due {
            let (esi, map2, now_fn, wake, out) = (self.esi.clone(), map.clone(), self.now.clone(), self.wake.clone(), self.out.clone());
            let job = move || {
                let r = fetch(&esi);
                let at = now_fn();
                out.fetch_sub(1, Ordering::SeqCst);
                let mut m = lock(&map2);
                let e = m.entry(key).or_default();
                e.busy = false;
                match r {
                    Ok(v) => {
                        e.data = Some(Arc::new(v));
                        e.error = None;
                    }
                    Err(err) => {
                        let retry = match err {
                            Error::Blocked { until } => until,
                            _ => at + RETRY,
                        };
                        e.error = Some((err.to_string(), retry));
                    }
                }
                drop(m);
                if let Some(ctx) = wake {
                    ctx.request_repaint();
                }
            };
            if self.inline {
                job();
            } else if std::thread::Builder::new().name("esi".into()).spawn(job).is_err() {
                // no thread to be had: say so, and try again later
                self.out.fetch_sub(1, Ordering::SeqCst);
                let mut m = lock(map);
                let e = m.entry(key).or_default();
                e.busy = false;
                e.error = Some(("no thread to ask ESI on".into(), now + RETRY));
            }
        }
        let m = lock(map);
        let e = &m[&key];
        Got { data: e.data.clone(), error: e.error.as_ref().map(|(s, _)| s.clone()), busy: e.busy }
    }

    /// work that a person asked for and the feed does not keep (a roster of pasted pilots takes four kinds of request, one after the
    /// other): `job` gets the shared ESI, so the limit and the back-off hold for it too, and a way to wake the window as it goes. It runs on
    /// a thread of its own, or right here in a picture or a test. Fails, saying so, when there is no thread to be had.
    pub fn run(&self, job: impl FnOnce(&Esi, &(dyn Fn() + Sync)) + Send + 'static) -> Result<(), String> {
        let (esi, wake) = (self.esi.clone(), self.wake.clone());
        let work = move || {
            let poke = || {
                if let Some(ctx) = &wake {
                    ctx.request_repaint();
                }
            };
            job(&esi, &poke);
            poke();
        };
        if self.inline {
            work();
            Ok(())
        } else {
            std::thread::Builder::new().name("esi-job".into()).spawn(work).map(|_| ()).map_err(|e| format!("no thread to ask ESI on: {e}"))
        }
    }

    /// the soonest moment something here wants asking again (seconds since the epoch), so that the window can sleep until then
    pub fn next_due(&self) -> Option<u64> {
        let books = lock(&self.books);
        let histories = lock(&self.histories);
        let (prices, systems) = (lock(&self.prices), lock(&self.systems));
        let (incursions, fw_systems, fw_stats) = (lock(&self.incursions), lock(&self.fw_systems), lock(&self.fw_stats));
        books
            .values()
            .filter_map(|e| due_at(e, |b| b.expires))
            .chain(histories.values().filter_map(|e| due_at(e, |h| h.expires)))
            .chain(prices.values().filter_map(|e| due_at(e, |p| p.expires)))
            .chain(systems.values().filter_map(|e| due_at(e, |s| s.expires)))
            .chain(incursions.values().filter_map(|e| due_at(e, |l| l.expires)))
            .chain(fw_systems.values().filter_map(|e| due_at(e, |l| l.expires)))
            .chain(fw_stats.values().filter_map(|e| due_at(e, |l| l.expires)))
            .min()
    }

    /// ESI asked to be left alone until then
    pub fn blocked_until(&self) -> Option<u64> {
        self.esi.blocked_until()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use evo_esi::{Reply, Transport};
    use std::sync::atomic::{AtomicU64, Ordering};

    type Script = Box<dyn Fn(usize) -> Result<Reply, String> + Send + Sync>;

    struct Fake {
        hits: Arc<Mutex<Vec<String>>>,
        script: Script,
    }

    impl Transport for Fake {
        fn get(&self, url: &str, _etag: Option<&str>) -> Result<Reply, String> {
            let n = {
                let mut h = self.hits.lock().unwrap();
                h.push(url.to_string());
                h.len()
            };
            (self.script)(n)
        }

        fn post(&self, _url: &str, _body: &str) -> Result<Reply, String> {
            Err("this stand-in does not take a POST".into())
        }
    }

    const T0: u64 = 1_798_299_000;
    const ROW: &str = r#"[{"duration":90,"is_buy_order":false,"issued":"2026-12-20T10:00:00Z","location_id":60003760,"min_volume":1,"order_id":1,"price":5.0,"range":"region","type_id":34,"volume_remain":10,"volume_total":20}]"#;

    fn ok(expires: u64) -> Result<Reply, String> {
        Ok(Reply { status: 200, expires: Some(expires), body: ROW.into(), ..Reply::default() })
    }

    fn feed(script: Script, inline: bool) -> (Feed, Arc<Mutex<Vec<String>>>, Arc<AtomicU64>) {
        let hits = Arc::new(Mutex::new(Vec::new()));
        let clock = Arc::new(AtomicU64::new(T0));
        let (c1, c2) = (clock.clone(), clock.clone());
        let esi = Arc::new(Esi::new("http://stand-in/latest", Box::new(Fake { hits: hits.clone(), script }), Box::new(move || c1.load(Ordering::SeqCst))));
        let now = move || c2.load(Ordering::SeqCst);
        let f = if inline { Feed::inline(esi, now) } else { Feed::new(esi, now, egui::Context::default()) };
        (f, hits, clock)
    }

    #[test]
    fn an_answer_is_asked_for_once_and_again_after_it_expires() {
        let (f, hits, clock) = feed(Box::new(|_| ok(T0 + 300)), true);
        let a = f.book(10000002, 34);
        assert_eq!(a.data.as_ref().unwrap().orders.len(), 1);
        assert!(a.error.is_none() && !a.busy);
        f.book(10000002, 34);
        assert_eq!(hits.lock().unwrap().len(), 1, "fresh: not asked again");
        assert_eq!(f.next_due(), Some(T0 + 300));
        clock.store(T0 + 300, Ordering::SeqCst);
        f.book(10000002, 34);
        assert_eq!(hits.lock().unwrap().len(), 2, "expired: asked again");
    }

    #[test]
    fn the_war_routes_are_each_asked_once_for_the_whole_game_and_wake_the_window_when_due() {
        let body = |n: usize| match n {
            1 | 4 => {
                r#"[{"constellation_id":20000017,"faction_id":500019,"has_boss":false,"infested_solar_systems":[30000119],"influence":0.5,"staging_solar_system_id":30000119,"state":"established","type":"Incursion"}]"#
            }
            2 | 5 => {
                r#"[{"contested":"contested","occupier_faction_id":500003,"owner_faction_id":500003,"solar_system_id":30002957,"victory_points":900,"victory_points_threshold":75000}]"#
            }
            _ => r#"[{"faction_id":500001,"kills":{"last_week":10},"pilots":5,"systems_controlled":64,"victory_points":{"last_week":20}}]"#,
        };
        let (f, hits, clock) =
            feed(Box::new(move |n| Ok(Reply { status: 200, expires: Some(T0 + 60 * n as u64), body: body(n).into(), ..Reply::default() })), true);
        assert_eq!(f.incursions().data.unwrap().rows[0].constellation_id, 20000017);
        assert_eq!(f.fw_systems().data.unwrap().rows[0].system_id, 30002957);
        assert_eq!(f.fw_stats().data.unwrap().rows[0].faction_id, 500001);
        let paths: Vec<String> = hits.lock().unwrap().iter().map(|u| u.split("/latest").nth(1).unwrap().to_string()).collect();
        assert_eq!(paths, ["/incursions/", "/fw/systems/", "/fw/stats/"]);
        f.incursions();
        f.fw_systems();
        f.fw_stats();
        assert_eq!(hits.lock().unwrap().len(), 3, "fresh: not asked again");
        assert_eq!(f.next_due(), Some(T0 + 60), "the soonest of the three");
        clock.store(T0 + 60, Ordering::SeqCst);
        f.fw_stats();
        assert_eq!(hits.lock().unwrap().len(), 3, "the stats are good for three minutes");
        f.incursions();
        assert_eq!(hits.lock().unwrap().len(), 4, "the incursions went stale");
        assert_eq!(f.next_due(), Some(T0 + 120), "now the systems are the soonest");
        clock.store(T0 + 120, Ordering::SeqCst);
        f.fw_systems();
        assert_eq!(hits.lock().unwrap().len(), 5);
        assert_eq!(f.next_due(), Some(T0 + 180), "now the stats are");
        clock.store(T0 + 180, Ordering::SeqCst);
        f.fw_stats();
        assert_eq!(hits.lock().unwrap().len(), 6);
    }

    #[test]
    fn a_failed_refresh_keeps_the_last_answer_and_says_why_and_tries_again_later() {
        let (f, hits, clock) = feed(Box::new(|n| if n == 1 { ok(T0 + 100) } else { Err("connection refused".into()) }), true);
        f.book(10000002, 34);
        clock.store(T0 + 100, Ordering::SeqCst);
        let b = f.book(10000002, 34);
        assert!(b.data.is_some(), "the old book is still there");
        assert!(b.error.as_deref().unwrap().contains("connection refused"));
        assert_eq!(hits.lock().unwrap().len(), 2);
        clock.store(T0 + 129, Ordering::SeqCst);
        f.book(10000002, 34);
        assert_eq!(hits.lock().unwrap().len(), 2, "not before the retry time");
        assert_eq!(f.next_due(), Some(T0 + 100 + RETRY));
        clock.store(T0 + 130, Ordering::SeqCst);
        f.book(10000002, 34);
        assert_eq!(hits.lock().unwrap().len(), 3);
    }

    #[test]
    fn when_esi_asks_for_quiet_nothing_is_asked_until_then() {
        let (f, hits, clock) = feed(Box::new(|_| Ok(Reply { status: 429, retry_after: Some(90), ..Reply::default() })), true);
        let g = f.book(10000002, 34);
        assert!(g.data.is_none() && g.error.as_deref().unwrap().contains("left alone"));
        assert_eq!(f.next_due(), Some(T0 + 90));
        assert_eq!(f.blocked_until(), Some(T0 + 90));
        clock.store(T0 + 89, Ordering::SeqCst);
        f.book(10000002, 34);
        f.book(10000043, 35);
        assert_eq!(hits.lock().unwrap().len(), 1, "no request of any kind inside the quiet");
    }

    #[test]
    fn a_book_and_a_history_are_kept_apart_per_region_and_type() {
        let (f, hits, _) = feed(
            Box::new(|n| if n == 3 { Ok(Reply { status: 200, body: "[]".into(), expires: Some(T0 + 60), ..Reply::default() }) } else { ok(T0 + 60) }),
            true,
        );
        f.book(10000002, 34);
        f.book(10000043, 34);
        let h = f.history(10000002, 34);
        assert!(h.data.unwrap().days.is_empty());
        assert_eq!(hits.lock().unwrap().len(), 3);
        let urls = hits.lock().unwrap().clone();
        assert!(
            urls[0].contains("/markets/10000002/orders/") && urls[1].contains("/markets/10000043/orders/") && urls[2].contains("/markets/10000002/history/")
        );
    }

    #[test]
    fn on_a_thread_the_frame_gets_the_answer_when_it_lands_and_never_waits() {
        let (f, hits, _) = feed(
            Box::new(|_| {
                std::thread::sleep(std::time::Duration::from_millis(150));
                ok(T0 + 300)
            }),
            false,
        );
        let started = std::time::Instant::now();
        let first = f.book(10000002, 34);
        assert!(started.elapsed() < std::time::Duration::from_millis(100), "the call returned before the request did");
        assert!(first.data.is_none() && first.busy);
        for _ in 0..100 {
            if !hits.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        f.book(10000002, 34);
        assert_eq!(hits.lock().unwrap().len(), 1, "asked once while it is out");
        let mut got = None;
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            let g = f.book(10000002, 34);
            if g.data.is_some() {
                got = Some(g);
                break;
            }
        }
        let g = got.expect("the answer landed");
        assert!(!g.busy && g.error.is_none());
        assert_eq!(hits.lock().unwrap().len(), 1);
    }

    #[test]
    fn the_prices_and_the_indices_are_one_answer_each_for_the_whole_game() {
        let (f, hits, _) = feed(
            Box::new(|n| {
                let body =
                    if n == 1 { r#"[{"type_id":34,"adjusted_price":5.5,"average_price":6.0}]"# } else { r#"[{"solar_system_id":30000142,"cost_indices":[]}]"# };
                Ok(Reply { status: 200, body: body.into(), expires: Some(T0 + 3600), ..Reply::default() })
            }),
            true,
        );
        assert_eq!(f.prices().data.unwrap().rows[0].adjusted, Some(5.5));
        assert_eq!(f.systems().data.unwrap().systems[0].system_id, 30000142);
        f.prices();
        f.systems();
        let urls = hits.lock().unwrap().clone();
        assert_eq!(urls.len(), 2, "each asked once");
        assert!(urls[0].ends_with("/markets/prices/") && urls[1].ends_with("/industry/systems/"));
        assert_eq!(f.next_due(), Some(T0 + 3600));
    }

    /// a transport that is slow and counts how many requests are inside it at once
    struct Slow {
        now: Arc<AtomicU64>,
        inside: Arc<AtomicUsize>,
        most: Arc<AtomicUsize>,
    }

    impl Transport for Slow {
        fn get(&self, _url: &str, _etag: Option<&str>) -> Result<Reply, String> {
            let n = self.inside.fetch_add(1, Ordering::SeqCst) + 1;
            self.most.fetch_max(n, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(40));
            self.inside.fetch_sub(1, Ordering::SeqCst);
            Ok(Reply { status: 200, body: ROW.into(), expires: Some(self.now.load(Ordering::SeqCst) + 300), ..Reply::default() })
        }

        fn post(&self, _url: &str, _body: &str) -> Result<Reply, String> {
            Err("this stand-in does not take a POST".into())
        }
    }

    #[test]
    fn no_more_than_six_requests_are_out_at_once_and_the_rest_wait_their_turn() {
        let (inside, most, now) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicU64::new(T0)));
        let esi = Arc::new(Esi::new(
            "http://stand-in/latest",
            Box::new(Slow { now: now.clone(), inside: inside.clone(), most: most.clone() }),
            Box::new({
                let n = now.clone();
                move || n.load(Ordering::SeqCst)
            }),
        ));
        let f = Feed::new(
            esi,
            {
                let n = now.clone();
                move || n.load(Ordering::SeqCst)
            },
            egui::Context::default(),
        );
        let types: Vec<u32> = (100..120).collect();
        let first: Vec<_> = types.iter().map(|t| f.book(10000002, *t)).collect();
        assert_eq!(first.iter().filter(|g| g.busy).count(), 6, "six went out");
        assert!(first[6..].iter().all(|g| !g.busy && g.data.is_none() && g.error.is_none()), "the rest are waiting, not failed");
        // the window asks again every frame; the ones that finished make room
        let mut done = 0;
        for _ in 0..400 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            done = types.iter().filter(|t| f.book(10000002, **t).data.is_some()).count();
            if done == types.len() {
                break;
            }
        }
        assert_eq!(done, types.len(), "every one was answered in the end");
        assert!(most.load(Ordering::SeqCst) <= OUT, "at most {OUT} at once, saw {}", most.load(Ordering::SeqCst));
    }

    #[test]
    fn a_job_runs_on_the_shared_esi_inline_or_on_a_thread_and_wakes_the_window() {
        let (f, hits, _) = feed(Box::new(|_| ok(T0 + 300)), true);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        f.run(move |esi, poke| {
            s2.lock().unwrap().push(esi.market_book(10000002, 34).map(|b| b.orders.len()).unwrap_or(0));
            poke();
        })
        .unwrap();
        assert_eq!(*seen.lock().unwrap(), [1], "inline: done before run() returned");
        f.book(10000002, 34);
        assert_eq!(hits.lock().unwrap().len(), 1, "the job's book went through the same cache as the feed's");

        let (f, _, _) = feed(Box::new(|_| ok(T0 + 300)), false);
        let (tx, rx) = std::sync::mpsc::channel();
        f.run(move |esi, _| tx.send(esi.market_book(10000002, 34).map(|b| b.orders.len()).ok()).unwrap()).unwrap();
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap(), Some(1), "on a thread, and it answered");
    }
}
