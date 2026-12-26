//! The client against CCP's real ESI: public market routes, no sign-in. Not part of the gate (the gate must pass with no network and
//! must not lean on a service that changes by the minute); run it by hand on a machine that can reach ESI:
//!
//!   cargo test -p evo-esi --test live -- --ignored --test-threads=1
//!
//! The checks name no price. They ask what must hold of any answer ESI gives: the book is walked to its end, every order once, the
//! second ask is served from the cache, an ask after `Expires` goes out with the `ETag`, a type nobody trades has an empty history.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use evo_esi::{Esi, Reply, Transport, Ureq};

const BASE: &str = "https://esi.evetech.net/latest";
const FORGE: u32 = 10_000_002;
const GLOBAL_PLEX_MARKET: u32 = 19_000_001;
const TRITANIUM: u32 = 34;
const PLEX: u32 = 44_992;
/// an Avatar: sold nowhere in Heimatar, so its history there is empty
const AVATAR: u32 = 11_567;
const HEIMATAR: u32 = 10_000_030;

/// what was asked, with which `ETag`, and what ESI said
type Asked = (String, Option<String>, u16);

/// the real socket, with a record of what was asked and with what
#[derive(Clone)]
struct Watched {
    inner: Arc<Ureq>,
    log: Arc<Mutex<Vec<Asked>>>,
}

impl Transport for Watched {
    fn get(&self, url: &str, if_none_match: Option<&str>) -> Result<Reply, String> {
        let reply = self.inner.get(url, if_none_match)?;
        self.log.lock().unwrap().push((url.to_string(), if_none_match.map(str::to_string), reply.status));
        Ok(reply)
    }

    fn post(&self, url: &str, body: &str) -> Result<Reply, String> {
        let reply = self.inner.post(url, body)?;
        self.log.lock().unwrap().push((format!("POST {url} {body}"), None, reply.status));
        Ok(reply)
    }
}

/// a client on the real ESI and a clock that can be pushed forward
fn live() -> (Esi, Watched, Arc<AtomicU64>) {
    let watched = Watched { inner: Arc::new(Ureq::new()), log: Arc::default() };
    let skew = Arc::new(AtomicU64::new(0));
    let s = skew.clone();
    let clock = Box::new(move || {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        now + s.load(Ordering::SeqCst)
    });
    (Esi::new(BASE, Box::new(watched.clone()), clock), watched, skew)
}

fn unique(orders: &[evo_esi::MarketOrder]) -> bool {
    let mut ids: Vec<u64> = orders.iter().map(|o| o.order_id).collect();
    ids.sort_unstable();
    ids.windows(2).all(|w| w[0] != w[1])
}

#[test]
#[ignore = "needs the live ESI"]
fn a_book_and_a_history_read_whole() {
    let (esi, _, _) = live();
    let book = esi.market_book(FORGE, TRITANIUM).expect("the book of Tritanium in The Forge");
    assert!(!book.orders.is_empty() && !book.truncated);
    assert!(book.orders.iter().any(|o| o.is_buy_order) && book.orders.iter().any(|o| !o.is_buy_order), "both sides rest there");
    assert!(unique(&book.orders), "each order once");
    assert!(book.orders.iter().all(|o| o.price > 0.0 && o.volume_remain > 0 && o.type_id == TRITANIUM));
    assert!(book.fetched <= book.expires);
    let hist = esi.market_history(FORGE, TRITANIUM).expect("its history");
    assert!(hist.days.len() > 30, "months of days");
    assert!(hist.days.windows(2).all(|w| w[0].date < w[1].date), "oldest first");
    assert!(hist.days.iter().all(|d| d.lowest <= d.average && d.average <= d.highest));
}

#[test]
#[ignore = "needs the live ESI"]
fn a_book_of_more_than_one_page_is_walked_to_its_end() {
    let (esi, watched, _) = live();
    let book = esi.market_book(GLOBAL_PLEX_MARKET, PLEX).expect("the book of PLEX");
    let pages = watched.log.lock().unwrap().len();
    assert!(pages >= 2, "PLEX has more than a thousand orders: {pages} page(s) read");
    assert!(book.orders.len() > 1000 && unique(&book.orders));
}

#[test]
#[ignore = "needs the live ESI"]
fn an_answer_is_reused_until_it_expires_and_then_asked_for_again_with_its_etag() {
    let (esi, watched, skew) = live();
    let first = esi.market_book(FORGE, TRITANIUM).unwrap();
    let asked = watched.log.lock().unwrap().len();
    let second = esi.market_book(FORGE, TRITANIUM).unwrap();
    assert_eq!(watched.log.lock().unwrap().len(), asked, "the second ask never left the machine");
    assert_eq!(first, second);
    // past `Expires`: the client asks again and says which version it holds
    skew.store(first.expires.saturating_sub(first.fetched) + 5, Ordering::SeqCst);
    let third = esi.market_book(FORGE, TRITANIUM).expect("revalidated or fetched again");
    let log = watched.log.lock().unwrap();
    let (_, sent, status) = log.last().unwrap();
    assert_eq!(log.len(), asked + 1);
    assert!(sent.is_some(), "the ETag went out");
    assert!(matches!(status, 200 | 304), "ESI said {status}");
    eprintln!("the revalidation was answered {status}");
    assert!(unique(&third.orders));
}

#[test]
#[ignore = "needs the live ESI"]
fn a_type_nobody_trades_has_an_empty_history_and_every_hub_has_a_book() {
    let (esi, _, _) = live();
    let hist = esi.market_history(HEIMATAR, AVATAR).expect("an empty history is not a failure");
    assert!(hist.days.is_empty());
    for region in [10_000_002, 10_000_043, 10_000_032, 10_000_030, 10_000_042] {
        let book = esi.market_book(region, TRITANIUM).unwrap_or_else(|e| panic!("region {region}: {e}"));
        assert!(!book.orders.is_empty(), "region {region}");
    }
}

const JITA: u32 = 30_000_142;

#[test]
#[ignore = "needs the live ESI"]
fn the_published_prices_and_cost_indices_read_whole() {
    let (esi, _, _) = live();
    let prices = esi.market_prices().expect("/markets/prices/");
    assert!(prices.rows.len() > 5000, "{} types priced", prices.rows.len());
    let trit = prices.rows.iter().find(|r| r.type_id == TRITANIUM).expect("Tritanium is priced");
    assert!(trit.adjusted.is_some_and(|p| p > 0.0) && trit.average.is_some_and(|p| p > 0.0));
    assert!(prices.rows.windows(2).all(|w| w[0].type_id != w[1].type_id), "each type once");
    assert!(prices.fetched <= prices.expires);

    let systems = esi.industry_systems().expect("/industry/systems/");
    assert!(systems.systems.len() > 3000, "{} systems with indices", systems.systems.len());
    let jita = systems.systems.iter().find(|s| s.system_id == JITA).expect("Jita has indices");
    let m = jita.index("manufacturing").expect("a manufacturing index");
    assert!(m > 0.0 && m < 1.0, "an index is a fraction: {m}");
    assert!(systems.systems.iter().any(|s| s.index("reaction").is_some()), "some system has a reaction index");
    eprintln!("{} types priced, {} systems indexed, Jita manufacturing {m}", prices.rows.len(), systems.systems.len());
}

/// the head of the Caldari Navy's agents, an NPC: a stable stand-in for a pilot, so that no player is named here
const NAVY_AGENT: u64 = 3_004_069;
const CALDARI_NAVY: u64 = 1_000_035;

#[test]
#[ignore = "needs the live ESI"]
fn a_roster_resolves_from_names_to_who_flies_with_whom() {
    let (esi, watched, _) = live();
    let names: Vec<String> = ["Mininela Erinen", "Caldari Navy", "Nobody By This Name At All 7", "Jita"].map(String::from).to_vec();
    let ids = esi.universe_ids(&names).expect("/universe/ids/");
    let all: Vec<&str> = ids.kinds.iter().flat_map(|(_, v)| v.iter().map(|n| n.name.as_str())).collect();
    assert!(!all.iter().any(|n| n.starts_with("Nobody")), "a name that is nothing is in no list: {ids:?}");
    assert!(ids.kind("corporations").iter().any(|c| c.id == CALDARI_NAVY), "{ids:?}");
    assert!(ids.kind("systems").iter().any(|s| s.id == u64::from(JITA) && s.name == "Jita"), "{ids:?}");
    // an NPC is an agent to ESI, not a character (which is why a local list of NPCs resolves to nothing)
    assert!(ids.kind("agents").iter().any(|a| a.id == NAVY_AGENT && a.name == "Mininela Erinen"), "{ids:?}");
    assert!(ids.kind("characters").is_empty());

    let aff = esi.affiliations(&[NAVY_AGENT]).expect("/characters/affiliation/");
    assert_eq!((aff.len(), aff[0].character_id, aff[0].corporation_id), (1, NAVY_AGENT, CALDARI_NAVY));
    assert_eq!(aff[0].alliance_id, None);

    let named = esi.names(&[CALDARI_NAVY, NAVY_AGENT]).expect("/universe/names/");
    assert!(named.iter().any(|n| n.id == CALDARI_NAVY && n.category == "corporation" && n.name == "Caldari Navy"), "{named:?}");

    let sheet = esi.character(NAVY_AGENT).expect("/characters/{id}/");
    assert_eq!((sheet.name.as_str(), sheet.corporation_id), ("Mininela Erinen", CALDARI_NAVY));
    assert!(sheet.security_status.is_none_or(|s| (-10.0..=10.0).contains(&s)));

    // ask again: nothing more goes out
    let before = watched.log.lock().unwrap().len();
    esi.universe_ids(&names).unwrap();
    esi.affiliations(&[NAVY_AGENT]).unwrap();
    esi.character(NAVY_AGENT).unwrap();
    assert_eq!(watched.log.lock().unwrap().len(), before, "the second round was kept");
    eprintln!("roster routes read: {} kinds of name, security status {:?}", ids.kinds.len(), sheet.security_status);
}
