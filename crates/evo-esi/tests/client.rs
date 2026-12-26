//! The client against a stand-in ESI on the loopback, with the real HTTP stack (ureq) in between and a clock the test moves by hand.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use evo_esi::{Error, Esi, Ureq, http_date, parse_orders};

#[derive(Clone, Debug)]
struct Hit {
    path: String,
    headers: HashMap<String, String>,
}

struct Resp {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: String,
}

fn ok(body: String) -> Resp {
    Resp { status: 200, headers: vec![], body }
}

struct StandIn {
    base: String,
    hits: Arc<Mutex<Vec<Hit>>>,
}

impl StandIn {
    fn start(handler: impl Fn(&Hit, usize) -> Resp + Send + 'static) -> StandIn {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/latest", listener.local_addr().unwrap());
        let hits: Arc<Mutex<Vec<Hit>>> = Arc::default();
        let seen = hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut r = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 {
                    continue;
                }
                let path = line.split(' ').nth(1).unwrap_or("").to_string();
                let mut headers = HashMap::new();
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h == "\r\n" || h.is_empty() {
                        break;
                    }
                    if let Some((k, v)) = h.trim_end().split_once(": ") {
                        headers.insert(k.to_ascii_lowercase(), v.to_string());
                    }
                }
                let hit = Hit { path, headers };
                let n = {
                    let mut s = seen.lock().unwrap();
                    s.push(hit.clone());
                    s.len()
                };
                let resp = handler(&hit, n);
                let mut out =
                    format!("HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\nContent-Type: application/json\r\n", resp.status, resp.body.len());
                for (k, v) in &resp.headers {
                    out.push_str(&format!("{k}: {v}\r\n"));
                }
                out.push_str("\r\n");
                let _ = stream.write_all(out.as_bytes());
                let _ = stream.write_all(resp.body.as_bytes());
                let _ = stream.flush();
                let _ = r.read(&mut [0u8; 1]);
            }
        });
        StandIn { base, hits }
    }

    fn hits(&self) -> Vec<Hit> {
        self.hits.lock().unwrap().clone()
    }

    fn client(&self, now: &Arc<AtomicU64>) -> Esi {
        let t = now.clone();
        Esi::new(self.base.clone(), Box::new(Ureq::new()), Box::new(move || t.load(Ordering::SeqCst)))
    }
}

const T0: u64 = 1_798_299_000;

fn clock() -> Arc<AtomicU64> {
    Arc::new(AtomicU64::new(T0))
}

fn order(id: u64, buy: bool, price: f64) -> String {
    format!(
        r#"{{"duration":90,"is_buy_order":{buy},"issued":"2026-12-20T10:00:00Z","location_id":60003760,"min_volume":1,"order_id":{id},"price":{price},"range":"region","type_id":34,"volume_remain":10,"volume_total":20}}"#
    )
}

fn page_of(from: u64, n: u64) -> String {
    format!("[{}]", (from..from + n).map(|i| order(i, i % 2 == 0, 5.0 + i as f64 / 1000.0)).collect::<Vec<_>>().join(","))
}

fn page_no(path: &str) -> u64 {
    path.rsplit("page=").next().unwrap().parse().unwrap()
}

#[test]
fn a_book_is_asked_for_the_way_ccp_documents_it_and_read_whole() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("fixtures/mock-esi.json")).unwrap();
    let rows = fixture["books"]["10000002/34"].to_string();
    let want = parse_orders(&rows).unwrap();
    let srv = StandIn::start(move |_, _| Resp { status: 200, headers: vec![("Expires", http_date(T0 + 300)), ("ETag", "\"a\"".into())], body: rows.clone() });
    let now = clock();
    let book = srv.client(&now).market_book(10000002, 34).unwrap();
    assert_eq!(book.orders, want);
    assert!(!book.truncated);
    assert_eq!((book.fetched, book.expires), (T0, T0 + 300));
    let hits = srv.hits();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "/latest/markets/10000002/orders/?order_type=all&type_id=34&page=1");
    let ua = &hits[0].headers["user-agent"];
    assert!(ua.starts_with("evevoid/") && ua.contains("github.com/avoidableslop/evevoid"), "{ua}");
    assert!(!ua.contains('@'), "no contact address of a person: {ua}");
    assert_eq!(hits[0].headers["accept"], "application/json");
    assert!(!hits[0].headers.contains_key("if-none-match"));
}

#[test]
fn pages_are_walked_until_a_short_one_and_an_order_that_moved_is_counted_once() {
    let srv = StandIn::start(|h, _| match page_no(&h.path) {
        1 => ok(page_of(1, 1000)),
        2 => ok(page_of(1001, 1000)),
        // order 2000 moved from page 2 to page 3 while the book was read
        3 => ok(format!("[{},{}]", order(2000, true, 9.0), order(5000, false, 7.0))),
        p => panic!("page {p} was asked for"),
    });
    let book = srv.client(&clock()).market_book(10000002, 34).unwrap();
    assert_eq!(book.orders.len(), 2001, "2000 + the one new order; the moved one only once");
    assert!(!book.truncated);
    assert_eq!(srv.hits().len(), 3);
}

#[test]
fn a_book_that_ends_on_a_full_page_ends_at_the_404_after_it() {
    let srv = StandIn::start(|h, _| match page_no(&h.path) {
        1 => ok(page_of(1, 1000)),
        _ => Resp { status: 404, headers: vec![], body: r#"{"error":"Requested page does not exist!"}"#.into() },
    });
    let book = srv.client(&clock()).market_book(10000002, 34).unwrap();
    assert_eq!(book.orders.len(), 1000);
    assert!(!book.truncated);
}

#[test]
fn a_404_on_the_first_page_and_a_failure_on_a_later_one_are_failures_not_short_books() {
    let srv = StandIn::start(|_, _| Resp { status: 404, headers: vec![], body: r#"{"error":"Type not found"}"#.into() });
    let e = srv.client(&clock()).market_book(1, 34).unwrap_err();
    assert!(matches!(e, Error::Status { code: 404, .. }), "{e}");
    let srv = StandIn::start(|h, _| match page_no(&h.path) {
        1 => ok(page_of(1, 1000)),
        _ => Resp { status: 500, headers: vec![], body: "boom".into() },
    });
    let e = srv.client(&clock()).market_book(10000002, 34).unwrap_err();
    assert!(matches!(&e, Error::Status { code: 500, text, .. } if text == "boom"), "a partial book is not the book: {e}");
}

#[test]
fn ten_pages_are_the_most_and_a_longer_book_says_so() {
    let srv = StandIn::start(|h, _| {
        let p = page_no(&h.path);
        ok(page_of(p * 1000, 1000))
    });
    let book = srv.client(&clock()).market_book(10000002, 34).unwrap();
    assert_eq!(srv.hits().len(), 10);
    assert_eq!(book.orders.len(), 10_000);
    assert!(book.truncated);
}

#[test]
fn an_answer_is_reused_until_it_expires_then_asked_again_with_its_etag() {
    let srv = StandIn::start(|h, n| {
        let exp = ("Expires", http_date(T0 + 300 * n as u64));
        match h.headers.get("if-none-match") {
            Some(t) if t == "\"v1\"" => Resp { status: 304, headers: vec![exp, ("ETag", "\"v1\"".into())], body: String::new() },
            _ => Resp { status: 200, headers: vec![exp, ("ETag", "\"v1\"".into())], body: page_of(1, 3) },
        }
    });
    let now = clock();
    let esi = srv.client(&now);
    let a = esi.market_book(10000002, 34).unwrap();
    assert_eq!(a.orders.len(), 3);
    now.store(T0 + 299, Ordering::SeqCst);
    esi.market_book(10000002, 34).unwrap();
    assert_eq!(srv.hits().len(), 1, "fresh: no request at all");
    now.store(T0 + 300, Ordering::SeqCst);
    let b = esi.market_book(10000002, 34).unwrap();
    let hits = srv.hits();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[1].headers["if-none-match"], "\"v1\"");
    assert_eq!(b.orders, a.orders, "a 304 keeps the book");
    assert_eq!(b.fetched, T0, "and says how old it is");
    assert_eq!(b.expires, T0 + 600, "with the new expiry");
    now.store(T0 + 599, Ordering::SeqCst);
    esi.market_book(10000002, 34).unwrap();
    assert_eq!(srv.hits().len(), 2);
}

#[test]
fn an_answer_with_no_expiry_is_kept_a_minute_and_one_in_the_past_a_few_seconds() {
    let srv = StandIn::start(|_, _| ok(page_of(1, 2)));
    let now = clock();
    let esi = srv.client(&now);
    assert_eq!(esi.market_book(10000002, 34).unwrap().expires, T0 + 60);
    let srv = StandIn::start(|_, _| Resp { status: 200, headers: vec![("Expires", http_date(T0 - 1000))], body: page_of(1, 2) });
    assert_eq!(srv.client(&now).market_book(10000002, 34).unwrap().expires, T0 + 5, "never hammered");
}

#[test]
fn the_error_limit_and_the_rate_limit_keep_it_quiet_until_the_time_they_name() {
    let srv = StandIn::start(|_, n| match n {
        1 => Resp { status: 420, headers: vec![("X-ESI-Error-Limit-Reset", "45".into())], body: r#"{"error":"error limited"}"#.into() },
        2 => Resp { status: 429, headers: vec![("Retry-After", "30".into())], body: "slow down".into() },
        _ => ok(page_of(1, 2)),
    });
    let now = clock();
    let esi = srv.client(&now);
    assert_eq!(esi.market_book(10000002, 34).unwrap_err(), Error::Blocked { until: T0 + 45 });
    assert_eq!(esi.blocked_until(), Some(T0 + 45));
    now.store(T0 + 44, Ordering::SeqCst);
    assert!(matches!(esi.market_book(10000002, 35), Err(Error::Blocked { .. })));
    assert_eq!(srv.hits().len(), 1, "nothing was asked while it was blocked");
    now.store(T0 + 45, Ordering::SeqCst);
    assert_eq!(esi.market_book(10000002, 34).unwrap_err(), Error::Blocked { until: T0 + 75 }, "429 and its Retry-After");
    assert_eq!(srv.hits().len(), 2);
    now.store(T0 + 75, Ordering::SeqCst);
    assert_eq!(esi.blocked_until(), None);
    assert_eq!(esi.market_book(10000002, 34).unwrap().orders.len(), 2);
}

#[test]
fn a_nearly_spent_error_limit_stops_it_even_on_a_good_answer() {
    let srv = StandIn::start(|_, _| Resp {
        status: 200,
        headers: vec![("X-ESI-Error-Limit-Remain", "12".into()), ("X-ESI-Error-Limit-Reset", "50".into()), ("Expires", http_date(T0 + 300))],
        body: page_of(1, 2),
    });
    let now = clock();
    let esi = srv.client(&now);
    assert_eq!(esi.market_book(10000002, 34).unwrap().orders.len(), 2, "the answer itself is good");
    assert_eq!(esi.blocked_until(), Some(T0 + 50));
    assert!(matches!(esi.market_book(10000002, 35), Err(Error::Blocked { until }) if until == T0 + 50));
    assert_eq!(esi.market_book(10000002, 34).unwrap().orders.len(), 2, "what it already has is still served");
    assert_eq!(srv.hits().len(), 1);
}

#[test]
fn a_200_that_is_not_a_book_is_refused_and_not_kept() {
    let srv = StandIn::start(|_, n| if n == 1 { ok(r#"{"error":"nope"}"#.into()) } else { ok(page_of(1, 2)) });
    let now = clock();
    let esi = srv.client(&now);
    assert!(matches!(esi.market_book(10000002, 34), Err(Error::Shape(_))));
    assert_eq!(esi.market_book(10000002, 34).unwrap().orders.len(), 2, "the bad answer was not cached");
}

#[test]
fn a_dead_port_is_a_transport_error() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/latest", l.local_addr().unwrap());
    drop(l);
    let esi = Esi::new(base, Box::new(Ureq::new()), Box::new(|| T0));
    assert!(matches!(esi.market_book(10000002, 34), Err(Error::Transport(_))));
}

#[test]
fn the_history_is_read_from_its_own_route() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("fixtures/mock-esi.json")).unwrap();
    let rows = fixture["history"]["10000002/34"].to_string();
    let srv = StandIn::start(move |_, _| Resp { status: 200, headers: vec![("Expires", http_date(T0 + 3600))], body: rows.clone() });
    let h = srv.client(&clock()).market_history(10000002, 34).unwrap();
    assert_eq!(h.days.len(), 90);
    assert_eq!(srv.hits()[0].path, "/latest/markets/10000002/history/?type_id=34");
    assert_eq!(h.expires, T0 + 3600);
}

#[test]
fn the_cache_is_bounded_and_drops_what_expires_first() {
    let srv = StandIn::start(|h, _| {
        // the type id is in the query: later types expire later
        let t: u64 = h.path.split("type_id=").nth(1).unwrap().split('&').next().unwrap().parse().unwrap();
        Resp { status: 200, headers: vec![("Expires", http_date(T0 + 1000 + t))], body: page_of(t, 1) }
    });
    let esi = srv.client(&clock());
    for t in 1..=257u32 {
        esi.market_book(10000002, t).unwrap();
    }
    assert_eq!(srv.hits().len(), 257);
    esi.market_book(10000002, 257).unwrap();
    assert_eq!(srv.hits().len(), 257, "the newest is still kept");
    esi.market_book(10000002, 1).unwrap();
    assert_eq!(srv.hits().len(), 258, "the first to expire was dropped to make room");
}

#[test]
fn a_404_on_the_history_is_nobody_trading_it_and_any_other_failure_is_a_failure() {
    let srv = StandIn::start(|_, _| Resp { status: 404, headers: vec![], body: r#"{"error":"Type not found"}"#.into() });
    let h = srv.client(&clock()).market_history(10000002, 34).unwrap();
    assert!(h.days.is_empty());
    assert_eq!((h.fetched, h.expires), (T0, T0 + 60));
    let srv = StandIn::start(|_, _| Resp { status: 500, headers: vec![], body: "boom".into() });
    assert!(matches!(srv.client(&clock()).market_history(10000002, 34), Err(Error::Status { code: 500, .. })));
}

#[test]
fn the_prices_and_the_cost_indices_come_from_their_own_routes_and_are_kept_for_what_ccp_says() {
    let srv = StandIn::start(|h, _| {
        let body = if h.path.ends_with("/markets/prices/") {
            r#"[{"adjusted_price":5.5,"average_price":6.25,"type_id":34},{"adjusted_price":100,"type_id":35}]"#
        } else {
            r#"[{"cost_indices":[{"activity":"manufacturing","cost_index":0.0314},{"activity":"reaction","cost_index":0.0001}],"solar_system_id":30000142}]"#
        };
        Resp { status: 200, headers: vec![("Expires", http_date(T0 + 3600))], body: body.into() }
    });
    let now = clock();
    let esi = srv.client(&now);
    let p = esi.market_prices().unwrap();
    assert_eq!(p.rows.len(), 2);
    assert_eq!((p.rows[0].type_id, p.rows[0].adjusted, p.rows[0].average), (34, Some(5.5), Some(6.25)));
    assert_eq!(p.rows[1].average, None, "a price CCP does not publish is not a zero");
    assert_eq!((p.fetched, p.expires), (T0, T0 + 3600));
    let s = esi.industry_systems().unwrap();
    assert_eq!((s.systems[0].system_id, s.systems[0].index("manufacturing"), s.systems[0].index("reaction")), (30000142, Some(0.0314), Some(0.0001)));
    let paths: Vec<String> = srv.hits().into_iter().map(|h| h.path).collect();
    assert_eq!(paths, ["/latest/markets/prices/", "/latest/industry/systems/"]);
    now.store(T0 + 3599, Ordering::SeqCst);
    esi.market_prices().unwrap();
    esi.industry_systems().unwrap();
    assert_eq!(srv.hits().len(), 2, "an hour is an hour: nothing more was asked");
}

#[test]
fn a_prices_or_indices_answer_of_the_wrong_shape_is_refused_and_not_kept() {
    let srv = StandIn::start(|h, n| {
        let good = if h.path.ends_with("/markets/prices/") { r#"[{"type_id":34,"adjusted_price":5}]"# } else { r#"[{"solar_system_id":1,"cost_indices":[]}]"# };
        ok(if n <= 2 { r#"{"error":"nope"}"#.into() } else { good.into() })
    });
    let esi = srv.client(&clock());
    assert!(matches!(esi.market_prices(), Err(Error::Shape(_))));
    assert!(matches!(esi.industry_systems(), Err(Error::Shape(_))));
    assert_eq!(esi.market_prices().unwrap().rows.len(), 1, "the bad answer was not cached");
    assert_eq!(esi.industry_systems().unwrap().systems.len(), 1);
}
