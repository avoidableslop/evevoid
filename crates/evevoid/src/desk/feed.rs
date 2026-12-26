//! Books and histories out of ESI without a frame ever waiting for one. A page asks for what it wants every frame; the feed starts the
//! request when there is none, when the answer has gone stale, or when a failure may be tried again, and hands back what it has: the last
//! good answer (kept while a newer one is on its way, and after a failed refresh), or the reason there is none. The window is woken when an
//! answer lands.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use std::time::{SystemTime, UNIX_EPOCH};

use evo_esi::{Book, Error, Esi, History, Ureq};

fn wall() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// a region and a type
pub type Key = (u32, u32);

/// a failed request is tried again after this long, unless ESI named a time itself
const RETRY: u64 = 30;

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

pub struct Feed {
    esi: Arc<Esi>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
    /// woken when an answer lands; none in a test
    wake: Option<egui::Context>,
    /// run the request in the caller (pictures and tests, which have nothing to wait for)
    inline: bool,
    books: Map<Book>,
    histories: Map<History>,
}

impl Feed {
    /// requests run on threads of their own and wake `ctx` when they land
    pub fn new(esi: Arc<Esi>, now: impl Fn() -> u64 + Send + Sync + 'static, ctx: egui::Context) -> Feed {
        Feed { esi, now: Arc::new(now), wake: Some(ctx), inline: false, books: Map::default(), histories: Map::default() }
    }

    /// every request is answered before the call returns
    pub fn inline(esi: Arc<Esi>, now: impl Fn() -> u64 + Send + Sync + 'static) -> Feed {
        Feed { esi, now: Arc::new(now), wake: None, inline: true, books: Map::default(), histories: Map::default() }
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
            e.busy |= due;
            due
        };
        if due {
            let (esi, map2, now_fn, wake) = (self.esi.clone(), map.clone(), self.now.clone(), self.wake.clone());
            let job = move || {
                let r = fetch(&esi);
                let at = now_fn();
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

    /// the soonest moment something here wants asking again (seconds since the epoch), so that the window can sleep until then
    pub fn next_due(&self) -> Option<u64> {
        let books = lock(&self.books);
        let histories = lock(&self.histories);
        books.values().filter_map(|e| due_at(e, |b| b.expires)).chain(histories.values().filter_map(|e| due_at(e, |h| h.expires))).min()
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
}
