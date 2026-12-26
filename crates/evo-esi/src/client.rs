use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{HistoryDay, MarketOrder, PriceRow, SystemIndices, parse_history, parse_industry_systems, parse_orders, parse_prices};

/// who is asking: the app and its page, nothing about the person using it
pub const USER_AGENT: &str = concat!("evevoid/", env!("CARGO_PKG_VERSION"), " (+https://github.com/avoidableslop/evevoid)");

/// ESI answers up to this many orders to a page; a shorter one is the last
const PAGE: usize = 1000;
/// eve's bound: ten thousand orders cover everything liquid
const MAX_PAGES: u32 = 10;
/// how long an answer with no usable `Expires` is kept, and the least any is kept: asking twice in a few seconds is never useful
const DEFAULT_TTL: u64 = 60;
const MIN_TTL: u64 = 5;
/// when the error limit left is this low, ESI is left alone until its window has passed
const LIMIT_FLOOR: u32 = 20;
const CACHE_ENTRIES: usize = 256;

/// what came back, with the headers that matter already read
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub etag: Option<String>,
    /// `Expires`, as seconds since the epoch
    pub expires: Option<u64>,
    /// `Retry-After`, in seconds
    pub retry_after: Option<u64>,
    /// `X-ESI-Error-Limit-Remain`
    pub error_limit_remain: Option<u32>,
    /// `X-ESI-Error-Limit-Reset`, in seconds
    pub error_limit_reset: Option<u64>,
    pub body: String,
}

/// the one place a socket is used; the tests put a stand-in behind it
pub trait Transport: Send + Sync {
    fn get(&self, url: &str, if_none_match: Option<&str>) -> Result<Reply, String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// the request did not get an answer
    Transport(String),
    /// ESI answered something else than the data
    Status { code: u16, path: String, text: String },
    /// ESI asked to be left alone until this time (seconds since the epoch)
    Blocked { until: u64 },
    /// ESI answered 200 with something that is not what the route returns
    Shape(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Transport(e) => write!(f, "no answer from ESI: {e}"),
            Error::Status { code, path, text } => write!(f, "ESI said {code} to {path}: {text}"),
            Error::Blocked { until } => write!(f, "ESI asked to be left alone until {}", crate::http_date(*until)),
            Error::Shape(e) => write!(f, "ESI sent something unexpected: {e}"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub region_id: u32,
    pub type_id: u32,
    pub orders: Vec<MarketOrder>,
    /// the book was longer than the ten pages read
    pub truncated: bool,
    /// when the oldest part of it was asked for, seconds since the epoch
    pub fetched: u64,
    /// when the first part of it goes stale
    pub expires: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct History {
    pub region_id: u32,
    pub type_id: u32,
    pub days: Vec<HistoryDay>,
    pub fetched: u64,
    pub expires: u64,
}

/// every type's published prices, the base of what a job costs to install
#[derive(Clone, Debug, PartialEq)]
pub struct Prices {
    pub rows: Vec<PriceRow>,
    pub fetched: u64,
    pub expires: u64,
}

/// the cost index of every activity in every solar system
#[derive(Clone, Debug, PartialEq)]
pub struct IndustrySystems {
    pub systems: Vec<SystemIndices>,
    pub fetched: u64,
    pub expires: u64,
}

struct Cached {
    etag: Option<String>,
    expires: u64,
    fetched: u64,
    body: String,
}

#[derive(Default)]
struct State {
    cache: HashMap<String, Cached>,
    blocked_until: u64,
}

pub struct Esi {
    base: String,
    transport: Box<dyn Transport>,
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
    state: Mutex<State>,
}

fn wall_clock() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Esi {
    /// CCP's ESI over HTTPS
    pub fn live() -> Esi {
        Esi::new("https://esi.evetech.net/latest", Box::new(crate::Ureq::new()), Box::new(wall_clock))
    }

    pub fn new(base: impl Into<String>, transport: Box<dyn Transport>, clock: Box<dyn Fn() -> u64 + Send + Sync>) -> Esi {
        Esi { base: base.into().trim_end_matches('/').to_string(), transport, clock, state: Mutex::new(State::default()) }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        // a panic while holding the lock leaves a cache that is still a cache
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// when asking is allowed again, if it is not now
    pub fn blocked_until(&self) -> Option<u64> {
        let until = self.state().blocked_until;
        (until > (self.clock)()).then_some(until)
    }

    fn block(&self, until: u64) {
        let mut s = self.state();
        s.blocked_until = s.blocked_until.max(until);
    }

    /// the text of one route, from the cache while it is fresh, revalidated with its ETag when it is stale, and checked before it is kept
    fn text(&self, path: &str, check: impl Fn(&str) -> Result<(), Error>) -> Result<(String, u64, u64), Error> {
        let url = format!("{}{path}", self.base);
        let now = (self.clock)();
        let etag = {
            let s = self.state();
            if let Some(c) = s.cache.get(&url)
                && now < c.expires
            {
                return Ok((c.body.clone(), c.fetched, c.expires));
            }
            if now < s.blocked_until {
                return Err(Error::Blocked { until: s.blocked_until });
            }
            s.cache.get(&url).and_then(|c| c.etag.clone())
        };
        let reply = self.transport.get(&url, etag.as_deref()).map_err(Error::Transport)?;
        let now = (self.clock)();
        if let Some(left) = reply.error_limit_remain.filter(|l| *l < LIMIT_FLOOR) {
            let _ = left;
            self.block(now + reply.error_limit_reset.unwrap_or(DEFAULT_TTL));
        }
        let ttl_end = |r: &Reply| r.expires.unwrap_or(now + DEFAULT_TTL).max(now + MIN_TTL);
        match reply.status {
            200 => {
                check(&reply.body)?;
                let expires = ttl_end(&reply);
                let mut s = self.state();
                if s.cache.len() >= CACHE_ENTRIES
                    && !s.cache.contains_key(&url)
                    && let Some(oldest) = s.cache.iter().min_by_key(|(_, c)| c.expires).map(|(k, _)| k.clone())
                {
                    s.cache.remove(&oldest);
                }
                s.cache.insert(url, Cached { etag: reply.etag, expires, fetched: now, body: reply.body.clone() });
                Ok((reply.body, now, expires))
            }
            304 => {
                let mut s = self.state();
                let Some(c) = s.cache.get_mut(&url) else {
                    return Err(Error::Status { code: 304, path: path.to_string(), text: "not modified, but nothing was asked with an ETag".into() });
                };
                c.expires = ttl_end(&reply);
                Ok((c.body.clone(), c.fetched, c.expires))
            }
            420 | 429 => {
                let wait = if reply.status == 429 { reply.retry_after } else { reply.error_limit_reset }.unwrap_or(DEFAULT_TTL);
                self.block(now + wait.max(1));
                Err(Error::Blocked { until: now + wait.max(1) })
            }
            code => Err(Error::Status { code, path: path.to_string(), text: reply.body.chars().take(200).collect() }),
        }
    }

    /// Eve's `getMarketBook`: pages until a short one, each order once, ten pages at most; a 404 past the first page is the end of the book.
    pub fn market_book(&self, region_id: u32, type_id: u32) -> Result<Book, Error> {
        let (mut seen, mut orders, mut truncated) = (HashSet::new(), Vec::new(), false);
        let (mut fetched, mut expires) = (u64::MAX, u64::MAX);
        for page in 1..=MAX_PAGES {
            let path = format!("/markets/{region_id}/orders/?order_type=all&type_id={type_id}&page={page}");
            let (body, at, until) = match self.text(&path, |b| parse_orders(b).map(drop)) {
                Ok(x) => x,
                Err(Error::Status { code: 404, .. }) if page > 1 => break,
                Err(e) => return Err(e),
            };
            let rows = parse_orders(&body)?;
            fetched = fetched.min(at);
            expires = expires.min(until);
            let full = rows.len() >= PAGE;
            for o in rows {
                if seen.insert(o.order_id) {
                    orders.push(o);
                }
            }
            if !full {
                break;
            }
            truncated = page == MAX_PAGES;
        }
        Ok(Book { region_id, type_id, orders, truncated, fetched, expires })
    }

    /// `/markets/prices/`: the adjusted and average price of every type that has one (CCP refreshes it about hourly)
    pub fn market_prices(&self) -> Result<Prices, Error> {
        let (body, fetched, expires) = self.text("/markets/prices/", |b| parse_prices(b).map(drop))?;
        Ok(Prices { rows: parse_prices(&body)?, fetched, expires })
    }

    /// `/industry/systems/`: the cost index of every activity in every system that has one
    pub fn industry_systems(&self) -> Result<IndustrySystems, Error> {
        let (body, fetched, expires) = self.text("/industry/systems/", |b| parse_industry_systems(b).map(drop))?;
        Ok(IndustrySystems { systems: parse_industry_systems(&body)?, fetched, expires })
    }

    /// the daily history of a type in a region
    pub fn market_history(&self, region_id: u32, type_id: u32) -> Result<History, Error> {
        let path = format!("/markets/{region_id}/history/?type_id={type_id}");
        let (body, fetched, expires) = match self.text(&path, |b| parse_history(b).map(drop)) {
            Ok(x) => x,
            // ESI's way of saying nobody has traded it there: an empty history (any other failure stays one, so that a gap is not kept as a quiet market)
            Err(Error::Status { code: 404, .. }) => {
                let now = (self.clock)();
                return Ok(History { region_id, type_id, days: Vec::new(), fetched: now, expires: now + DEFAULT_TTL });
            }
            Err(e) => return Err(e),
        };
        Ok(History { region_id, type_id, days: parse_history(&body)?, fetched, expires })
    }
}
