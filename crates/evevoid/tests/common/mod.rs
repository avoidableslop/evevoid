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
}

/// ESI that cannot be reached
pub fn down_feed() -> Feed {
    let esi = Esi::new("http://sample/latest", Box::new(Down), Box::new(|| NOW));
    Feed::inline(Arc::new(esi), || NOW)
}
