//! A stand-in for ESI that the pictures and the page tests read the market desk from: books and histories that eve's own mock ESI makes
//! (`tools/gen-esi-fixtures.mjs`). They are deterministic sample data, not market data: no price here is a price in the game.

#![allow(dead_code, reason = "each test binary that includes this uses some of it")]

use std::sync::Arc;

use evevoid::desk::feed::Feed;
use evo_esi::{Esi, Reply, Transport};

/// the moment the stand-in answers at (seconds since the epoch): 2026-12-26 15:30:00 UTC
pub const NOW: u64 = 1_798_299_000;

struct Sample {
    json: serde_json::Value,
}

impl Transport for Sample {
    fn get(&self, url: &str, _if_none_match: Option<&str>) -> Result<Reply, String> {
        let path = url.split("/latest").nth(1).ok_or("not an ESI route")?;
        let (route, query) = path.split_once('?').ok_or("no query")?;
        let parts: Vec<&str> = route.trim_matches('/').split('/').collect();
        let (region, what) = match parts.as_slice() {
            ["markets", region, what] => (*region, *what),
            _ => return Err(format!("no route {route}")),
        };
        let q = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}=")));
        let ty = q("type_id").ok_or("no type")?;
        let key = format!("{region}/{ty}");
        let not_found = |text: &str| Ok(Reply { status: 404, body: format!(r#"{{"error":"{text}"}}"#), ..Reply::default() });
        let rows = match what {
            "orders" => {
                if q("page") != Some("1") {
                    return not_found("Requested page does not exist!");
                }
                self.json["books"].get(&key)
            }
            "history" => self.json["history"].get(&key),
            _ => None,
        };
        match rows {
            Some(rows) => Ok(Reply { status: 200, expires: Some(NOW + 300), etag: None, body: rows.to_string(), ..Reply::default() }),
            None => not_found("Type not found"),
        }
    }

    fn post(&self, _url: &str, _body: &str) -> Result<Reply, String> {
        Err("this stand-in takes no POST".into())
    }
}

/// the five hubs' books of Tritanium, Pyerite, Mexallon, Isogen and Nocxium, and Jita's history of each
pub fn sample_feed() -> Feed {
    let json = serde_json::from_str(include_str!("../../../evo-esi/tests/fixtures/mock-esi.json")).expect("the sample fixture");
    let esi = Esi::new("http://sample/latest", Box::new(Sample { json }), Box::new(|| NOW));
    Feed::inline(Arc::new(esi), || NOW)
}

struct Down;

impl Transport for Down {
    fn get(&self, _url: &str, _etag: Option<&str>) -> Result<Reply, String> {
        Err("connection refused (a stand-in that is down)".into())
    }

    fn post(&self, _url: &str, _body: &str) -> Result<Reply, String> {
        Err("connection refused (a stand-in that is down)".into())
    }
}

/// ESI that cannot be reached
pub fn down_feed() -> Feed {
    let esi = Esi::new("http://sample/latest", Box::new(Down), Box::new(|| NOW));
    Feed::inline(Arc::new(esi), || NOW)
}

// ---- the industry desk's stand-in ------------------------------------------------------------------------------------------------------
//
// Jita's book of ANY type, made up from the type's number (a hash), and ESI's two published lists. The prices are sample data, like the
// rest of this file: a built thing costs about what its blueprint's materials cost, a little over, so that a picture of a job shows a profit
// that can be read, and no figure here is a figure in the game.

use evo_sde::Sde;
use evo_sde::industry::Industry;

const JITA_STATION: u64 = 60003760;

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// the price of one unit of a type in the stand-in's world
fn sample_price(ty: u32, depth: u32) -> f64 {
    let ind = Industry::get();
    if depth < 4
        && let Some(o) = ind.owner_of(ty)
    {
        let cost: f64 = o.blueprint.materials(o.activity).map(|l| sample_price(l.type_id, depth + 1) * f64::from(l.quantity)).sum();
        // 8 to 24 percent over what the materials cost, and never less than a isk
        let over = 1.08 + (mix(u64::from(ty)) % 17) as f64 / 100.0;
        return (cost / f64::from(o.per_run) * over).max(1.0);
    }
    // a raw thing: from a few isk to a few hundred thousand, evenly spread in the logarithm
    let u = (mix(u64::from(ty) * 31 + 7) % 10_000) as f64 / 10_000.0;
    (10f64.powf(0.5 + u * 5.0) * 100.0).round() / 100.0
}

fn rows(ty: u32) -> String {
    let p = sample_price(ty, 0);
    let scale = 4.0e7 / p.powf(0.75);
    let mut out = Vec::new();
    let mut id = u64::from(ty) * 100;
    for side in [false, true] {
        let mut price = if side { p * 0.93 } else { p };
        for k in 0..9u64 {
            let h = mix(u64::from(ty) * 977 + k * 13 + u64::from(side));
            let units = (scale * (0.05 + (h % 1000) as f64 / 1500.0) * if k < 2 { 0.2 } else { 1.0 }).max(1.0).round();
            let step = 1.0 + (0.002 + (h % 7) as f64 / 1000.0);
            price = if side { price / step } else { price * step };
            id += 1;
            let shown = (price * 100.0).round() / 100.0;
            out.push(format!(
                r#"{{"duration":90,"is_buy_order":{side},"issued":"2026-12-20T10:00:00Z","location_id":{JITA_STATION},"min_volume":1,"order_id":{id},"price":{shown},"range":"region","system_id":30000142,"type_id":{ty},"volume_remain":{units},"volume_total":{units}}}"#
            ));
        }
    }
    format!("[{}]", out.join(","))
}

fn all_prices() -> String {
    let rows: Vec<String> = Sde::get()
        .types()
        .iter()
        .filter(|t| t.marketable())
        .map(|t| format!(r#"{{"adjusted_price":{},"average_price":{},"type_id":{}}}"#, sample_price(t.id, 0) * 0.97, sample_price(t.id, 0), t.id))
        .collect();
    format!("[{}]", rows.join(","))
}

/// eight systems with an index each, the way ESI lists them (manufacturing and reaction, as fractions)
const SYSTEMS: [(u32, f64, f64); 8] = [
    (30000142, 0.0412, 0.0009),
    (30002187, 0.0268, 0.0071),
    (30002659, 0.0193, 0.0012),
    (30002510, 0.0157, 0.0004),
    (30002053, 0.0121, 0.0003),
    (30000144, 0.0088, 0.0002),
    (30000139, 0.0061, 0.0001),
    (30001161, 0.0049, 0.0001),
];

fn all_systems() -> String {
    let rows: Vec<String> = SYSTEMS
        .iter()
        .map(|(id, m, r)| {
            format!(r#"{{"cost_indices":[{{"activity":"manufacturing","cost_index":{m}}},{{"activity":"reaction","cost_index":{r}}}],"solar_system_id":{id}}}"#)
        })
        .collect();
    format!("[{}]", rows.join(","))
}

struct Made {
    prices: bool,
    systems: bool,
}

impl Transport for Made {
    fn get(&self, url: &str, _if_none_match: Option<&str>) -> Result<Reply, String> {
        let path = url.split("/latest").nth(1).ok_or("not an ESI route")?;
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        let q = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}=")));
        let gone = |text: &str| Ok(Reply { status: 404, body: format!(r#"{{"error":"{text}"}}"#), ..Reply::default() });
        let ok = |body: String| Ok(Reply { status: 200, expires: Some(NOW + 3600), body, ..Reply::default() });
        match route.trim_matches('/') {
            "markets/prices" if self.prices => ok(all_prices()),
            "industry/systems" if self.systems => ok(all_systems()),
            "markets/prices" | "industry/systems" => Err("connection refused (a stand-in that is down)".into()),
            r if r.starts_with("markets/10000002/orders") => {
                let ty: u32 = q("type_id").and_then(|t| t.parse().ok()).ok_or("no type")?;
                if q("page") != Some("1") {
                    return gone("Requested page does not exist!");
                }
                ok(rows(ty))
            }
            other => Err(format!("no route {other}")),
        }
    }

    fn post(&self, _url: &str, _body: &str) -> Result<Reply, String> {
        Err("this stand-in takes no POST".into())
    }
}

fn made(prices: bool, systems: bool) -> Feed {
    let esi = Esi::new("http://sample/latest", Box::new(Made { prices, systems }), Box::new(|| NOW));
    Feed::inline(Arc::new(esi), || NOW)
}

/// Jita's book of any type, ESI's prices and cost indices
pub fn industry_feed() -> Feed {
    made(true, true)
}

/// the same, but ESI's two lists cannot be had: books come, install costs cannot be worked out
pub fn industry_feed_without_lists() -> Feed {
    made(false, false)
}

// ---- the intel desk's stand-in ---------------------------------------------------------------------------------------------------------
//
// A world of invented pilots: any name is a pilot (unless it says it is nobody), with an id, a corporation, mostly an alliance and mostly a
// security status, all made from the name. The corporations and alliances are invented too. Nothing here is anyone in the game.

const CORPS: [(u64, &str); 9] = [
    (98_000_001, "Lantern Works"),
    (98_000_002, "Ash Meridian"),
    (98_000_003, "Quiet Harbour Syndicate"),
    (98_000_004, "Verdant Cartel"),
    (98_000_005, "Nine Lamps"),
    (98_000_006, "Salt and Cinder"),
    (98_000_007, "Kestrel Freight Co"),
    (98_000_008, "Low Tide Collective"),
    (98_000_009, "Brass Orchard"),
];

const ALLIANCES: [(u64, &str); 3] = [(99_000_001, "Lantern Accord"), (99_000_002, "Meridian League"), (99_000_003, "Open Ledger")];

fn hash_of(name: &str) -> u64 {
    name.bytes().fold(0x1234_5678_9abc_def0, |h, b| mix(h ^ u64::from(b)))
}

fn pilot_id(name: &str) -> u64 {
    90_000_000 + hash_of(name) % 9_000_000
}

/// the corporation of a pilot, from the pilot's number
fn corp_of(id: u64) -> (u64, &'static str) {
    CORPS[(mix(id) % 9) as usize]
}

/// the alliance of a corporation: the first five corporations are in one of three, the rest are on their own
fn alliance_of(corp: u64) -> Option<(u64, &'static str)> {
    let k = (corp - 98_000_001) as usize;
    (k < 5).then(|| ALLIANCES[k % 3])
}

fn sheet_sec(id: u64) -> Option<f64> {
    let h = mix(id ^ 0x55);
    (!h.is_multiple_of(11)).then(|| ((h >> 16) % 1600) as f64 / 100.0 - 10.0)
}

/// which of the intel stand-in's routes fail
#[derive(Clone, Copy, Default)]
pub struct IntelFails {
    pub names: bool,
    pub affiliation: bool,
    pub sheets: bool,
    pub orgs: bool,
}

struct Pilots {
    fails: IntelFails,
}

impl Pilots {
    fn gone(text: &str) -> Result<Reply, String> {
        Ok(Reply { status: 404, body: format!(r#"{{"error":"{text}"}}"#), ..Reply::default() })
    }

    fn ok(body: String) -> Result<Reply, String> {
        Ok(Reply { status: 200, expires: Some(NOW + 3600), body, ..Reply::default() })
    }
}

impl Transport for Pilots {
    fn get(&self, url: &str, _etag: Option<&str>) -> Result<Reply, String> {
        let path = url.split("/latest").nth(1).ok_or("not an ESI route")?;
        let route = path.split_once('?').map_or(path, |(r, _)| r).trim_matches('/');
        let id: u64 = route.strip_prefix("characters/").and_then(|r| r.trim_end_matches('/').parse().ok()).ok_or_else(|| format!("no route {route}"))?;
        if self.fails.sheets {
            return Err("connection refused (a stand-in that is down)".into());
        }
        let sec = sheet_sec(id).map_or(String::new(), |s| format!(r#","security_status":{s}"#));
        Pilots::ok(format!(r#"{{"name":"sample","corporation_id":{}{sec}}}"#, corp_of(id).0))
    }

    fn post(&self, url: &str, body: &str) -> Result<Reply, String> {
        let path = url.split("/latest").nth(1).ok_or("not an ESI route")?;
        let route = path.split_once('?').map_or(path, |(r, _)| r).trim_matches('/');
        let v: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("bad body: {e}"))?;
        let list = v.as_array().ok_or("not a list")?;
        match route {
            "universe/ids" => {
                if self.fails.names {
                    return Err("connection refused (a stand-in that is down)".into());
                }
                let found: Vec<String> = list
                    .iter()
                    .filter_map(|n| n.as_str())
                    .filter(|n| !n.contains("Nobody"))
                    .map(|n| format!(r#"{{"id":{},"name":"{n}"}}"#, pilot_id(n)))
                    .collect();
                Pilots::ok(if found.is_empty() { "{}".into() } else { format!(r#"{{"characters":[{}]}}"#, found.join(",")) })
            }
            "characters/affiliation" => {
                if self.fails.affiliation {
                    return Err("connection refused (a stand-in that is down)".into());
                }
                let rows: Vec<String> = list
                    .iter()
                    .filter_map(serde_json::Value::as_u64)
                    .map(|id| {
                        let (corp, _) = corp_of(id);
                        let ally = alliance_of(corp).map_or(String::new(), |(a, _)| format!(r#","alliance_id":{a}"#));
                        format!(r#"{{"character_id":{id},"corporation_id":{corp}{ally}}}"#)
                    })
                    .collect();
                Pilots::ok(format!("[{}]", rows.join(",")))
            }
            "universe/names" => {
                if self.fails.orgs {
                    return Err("connection refused (a stand-in that is down)".into());
                }
                let mut rows = Vec::new();
                for id in list.iter().filter_map(serde_json::Value::as_u64) {
                    if let Some((_, n)) = CORPS.iter().find(|(c, _)| *c == id) {
                        rows.push(format!(r#"{{"category":"corporation","id":{id},"name":"{n}"}}"#));
                    } else if let Some((_, n)) = ALLIANCES.iter().find(|(a, _)| *a == id) {
                        rows.push(format!(r#"{{"category":"alliance","id":{id},"name":"{n}"}}"#));
                    } else {
                        return Pilots::gone("Invalid IDs");
                    }
                }
                Pilots::ok(format!("[{}]", rows.join(",")))
            }
            other => Err(format!("no route {other}")),
        }
    }
}

/// a world of invented pilots, every route answering
pub fn intel_feed() -> Feed {
    intel_feed_failing(IntelFails::default())
}

/// the same, with the routes named failing
pub fn intel_feed_failing(fails: IntelFails) -> Feed {
    let esi = Esi::new("http://sample/latest", Box::new(Pilots { fails }), Box::new(|| NOW));
    Feed::inline(Arc::new(esi), || NOW)
}

/// the invented world's routes, to put behind something of a test's own
pub fn pilots_transport() -> Box<dyn Transport> {
    Box::new(Pilots { fails: IntelFails::default() })
}

/// what a local list copied from the game looks like: one pilot to a line, some not found (a name that says it is nobody)
pub fn local_paste(n: usize) -> String {
    const FIRST: [&str; 12] = ["Aldous", "Brenna", "Calder", "Delphine", "Evander", "Farrah", "Gideon", "Halcyon", "Isolde", "Jarrow", "Kestrel", "Lysander"];
    const LAST: [&str; 9] = ["Vane", "Orrin", "Thale", "Marsh", "Quill", "Rooke", "Sable", "Wren", "Ashby"];
    (0..n).map(|i| format!("{} {}", FIRST[i % FIRST.len()], LAST[(i * 7 + i / 12) % LAST.len()])).collect::<Vec<_>>().join("\n")
}

/// a directional scan as the game copies it: name, type and distance, with tabs between
pub const DSCAN_PASTE: &str = "Wren's Rifter\tRifter\t4.2 AU\nSable Court\tCatalyst\t1.9 AU\nQuill\tDrake\t12.8 AU\nAshby Prime\tAstero\t980 km\nMarsh Light\tCatalyst\t3,400 km\nWreck\tRifter Wreck\t45 km\nThale's Hauler\tBustard\t22.1 AU\nVane Station\tCaldari Navy Logistics Station\t0.5 AU\nRooke\tDrake\t7.7 AU\nOrrin Flight\tCatalyst\t2.4 AU\nSable Two\tRifter\t18.0 AU\nDrone\tHammerhead I\t5 km";

/// a probe scan
pub const SIGS_PASTE: &str = "KQT-481\tCosmic Signature\tGas Site\t12.5%\nBHN-209\tCosmic Signature\tCombat Site\t100.0%\nVLD-775\tCosmic Signature\tData Site\t45.2%\nPAZ-014\tCosmic Signature\tRelic Site\t0.0%\nXEW-366\tCosmic Signature\tWormhole\t\nRTM-902\tCosmic Signature\tCombat Site\t87.5%";
