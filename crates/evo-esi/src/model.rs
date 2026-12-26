//! What ESI says about a market, checked field by field. A 200 whose rows lack a field, or whose body is an error object, is not an empty
//! book: it is refused, as eve's own pages refuse a shape they do not know.

use serde_json::Value;

use crate::Error;

#[derive(Clone, Debug, PartialEq)]
pub struct MarketOrder {
    pub order_id: u64,
    pub type_id: u32,
    pub location_id: u64,
    pub system_id: Option<u32>,
    pub price: f64,
    pub volume_remain: u64,
    pub volume_total: u64,
    pub min_volume: u64,
    pub is_buy_order: bool,
    pub duration: u32,
    pub issued: String,
    pub range: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryDay {
    pub date: String,
    pub average: f64,
    pub highest: f64,
    pub lowest: f64,
    pub order_count: u64,
    pub volume: u64,
}

/// one row of `/markets/prices/`: the two prices CCP publishes for a type. Either may be missing (a type nobody has traded has no average;
/// a few have no adjusted price), and a missing one is `None`, never a zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PriceRow {
    pub type_id: u32,
    /// the price job costs are taken from
    pub adjusted: Option<f64>,
    pub average: Option<f64>,
}

/// one row of `/industry/systems/`: the cost index of each activity in a solar system, as a fraction (0.03 is 3 %)
#[derive(Clone, Debug, PartialEq)]
pub struct SystemIndices {
    pub system_id: u32,
    pub indices: Vec<(String, f64)>,
}

impl SystemIndices {
    /// the index of one activity (`manufacturing`, `reaction`, `researching_time_efficiency`, ...), when the system has one
    pub fn index(&self, activity: &str) -> Option<f64> {
        self.indices.iter().find(|(a, _)| a == activity).map(|(_, i)| *i)
    }
}

/// one row of `/incursions/`: an incursion of Sansha's Nation, its staging system and how far it has got
#[derive(Clone, Debug, PartialEq)]
pub struct Incursion {
    pub constellation_id: u32,
    pub faction_id: u32,
    pub has_boss: bool,
    pub infested: Vec<u32>,
    /// 0 to 1
    pub influence: f64,
    pub staging_id: u32,
    /// `established`, `mobilizing` or `withdrawing`
    pub state: String,
}

/// one row of `/fw/systems/`: a system of the war zone, who owns it, who holds it, and how far the holder is from flipping it
#[derive(Clone, Debug, PartialEq)]
pub struct FwSystem {
    pub system_id: u32,
    /// `uncontested`, `contested`, `vulnerable` or `captured`
    pub contested: String,
    pub owner: Option<u32>,
    pub occupier: Option<u32>,
    /// a row that lacks it counts as none
    pub victory_points: f64,
    /// a row that lacks it counts as none (and then there is no way to tell how far a system is)
    pub threshold: f64,
}

/// one row of `/fw/stats/`: what a faction did last week, and how many pilots and systems it has
#[derive(Clone, Debug, PartialEq)]
pub struct FwStat {
    pub faction_id: u32,
    pub pilots: f64,
    pub systems_controlled: f64,
    pub kills_last_week: f64,
    pub victory_points_last_week: f64,
}

/// an id and its name, as `/universe/ids/` gives them
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedId {
    pub id: u64,
    pub name: String,
}

/// what `/universe/ids/` made of a list of names: for each kind (`characters`, `corporations`, `alliances`, `systems`, ...) that anything
/// was found for, what was found. A name that is nothing is in none of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ids {
    pub kinds: Vec<(String, Vec<NamedId>)>,
}

impl Ids {
    pub fn kind(&self, kind: &str) -> &[NamedId] {
        self.kinds.iter().find(|(k, _)| k == kind).map_or(&[], |(_, v)| v)
    }
}

/// who a pilot flies with, from `/characters/affiliation/`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Affiliation {
    pub character_id: u64,
    pub corporation_id: u64,
    pub alliance_id: Option<u64>,
    pub faction_id: Option<u64>,
}

/// an id with its kind and its name, from `/universe/names/`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub category: String,
    pub id: u64,
    pub name: String,
}

/// the public sheet of a pilot, from `/characters/{id}/`
#[derive(Clone, Debug, PartialEq)]
pub struct Character {
    pub name: String,
    pub corporation_id: u64,
    pub alliance_id: Option<u64>,
    pub faction_id: Option<u64>,
    /// `-10.0` to `10.0`; a pilot who was never given one has none
    pub security_status: Option<f64>,
}

fn shape(what: &str, i: usize, field: &str) -> Error {
    Error::Shape(format!("{what}[{i}]: {field} is missing or not what it should be"))
}

fn uint(o: &Value, k: &str) -> Option<u64> {
    o.get(k)?.as_u64()
}

fn price(o: &Value, k: &str) -> Option<f64> {
    o.get(k)?.as_f64().filter(|p| p.is_finite() && *p >= 0.0)
}

pub fn parse_orders(body: &str) -> Result<Vec<MarketOrder>, Error> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Shape(format!("not JSON: {e}")))?;
    let rows = v.as_array().ok_or_else(|| Error::Shape("a book is a list of orders".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for (i, o) in rows.iter().enumerate() {
        let bad = |f: &str| shape("orders", i, f);
        out.push(MarketOrder {
            order_id: uint(o, "order_id").ok_or_else(|| bad("order_id"))?,
            type_id: u32::try_from(uint(o, "type_id").ok_or_else(|| bad("type_id"))?).map_err(|_| bad("type_id"))?,
            location_id: uint(o, "location_id").ok_or_else(|| bad("location_id"))?,
            system_id: match o.get("system_id") {
                None | Some(Value::Null) => None,
                Some(s) => Some(s.as_u64().and_then(|x| u32::try_from(x).ok()).ok_or_else(|| bad("system_id"))?),
            },
            price: price(o, "price").ok_or_else(|| bad("price"))?,
            volume_remain: uint(o, "volume_remain").ok_or_else(|| bad("volume_remain"))?,
            volume_total: uint(o, "volume_total").ok_or_else(|| bad("volume_total"))?,
            min_volume: uint(o, "min_volume").ok_or_else(|| bad("min_volume"))?,
            is_buy_order: o.get("is_buy_order").and_then(Value::as_bool).ok_or_else(|| bad("is_buy_order"))?,
            duration: u32::try_from(uint(o, "duration").ok_or_else(|| bad("duration"))?).map_err(|_| bad("duration"))?,
            issued: o.get("issued").and_then(Value::as_str).ok_or_else(|| bad("issued"))?.to_string(),
            range: o.get("range").and_then(Value::as_str).ok_or_else(|| bad("range"))?.to_string(),
        });
    }
    Ok(out)
}

pub fn parse_history(body: &str) -> Result<Vec<HistoryDay>, Error> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Shape(format!("not JSON: {e}")))?;
    let rows = v.as_array().ok_or_else(|| Error::Shape("a history is a list of days".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for (i, d) in rows.iter().enumerate() {
        let bad = |f: &str| shape("history", i, f);
        out.push(HistoryDay {
            date: d.get("date").and_then(Value::as_str).ok_or_else(|| bad("date"))?.to_string(),
            average: price(d, "average").ok_or_else(|| bad("average"))?,
            highest: price(d, "highest").ok_or_else(|| bad("highest"))?,
            lowest: price(d, "lowest").ok_or_else(|| bad("lowest"))?,
            order_count: uint(d, "order_count").ok_or_else(|| bad("order_count"))?,
            volume: uint(d, "volume").ok_or_else(|| bad("volume"))?,
        });
    }
    Ok(out)
}

fn small(o: &Value, k: &str) -> Option<u32> {
    u32::try_from(uint(o, k)?).ok()
}

/// `/markets/prices/`
pub fn parse_prices(body: &str) -> Result<Vec<PriceRow>, Error> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Shape(format!("not JSON: {e}")))?;
    let rows = v.as_array().ok_or_else(|| Error::Shape("prices are a list of types".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for (i, r) in rows.iter().enumerate() {
        let bad = |f: &str| shape("prices", i, f);
        // a price that is there must be a number; one that is not there is not a zero
        let maybe = |k: &str| match r.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(_) => price(r, k).map(Some).ok_or_else(|| bad(k)),
        };
        out.push(PriceRow {
            type_id: small(r, "type_id").ok_or_else(|| bad("type_id"))?,
            adjusted: maybe("adjusted_price")?,
            average: maybe("average_price")?,
        });
    }
    Ok(out)
}

/// `/industry/systems/`
pub fn parse_industry_systems(body: &str) -> Result<Vec<SystemIndices>, Error> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Shape(format!("not JSON: {e}")))?;
    let rows = v.as_array().ok_or_else(|| Error::Shape("the indices are a list of systems".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for (i, s) in rows.iter().enumerate() {
        let bad = |f: &str| shape("systems", i, f);
        let list = s.get("cost_indices").and_then(Value::as_array).ok_or_else(|| bad("cost_indices"))?;
        let mut indices = Vec::with_capacity(list.len());
        for c in list {
            let activity = c.get("activity").and_then(Value::as_str).ok_or_else(|| bad("cost_indices.activity"))?;
            indices.push((activity.to_string(), price(c, "cost_index").ok_or_else(|| bad("cost_indices.cost_index"))?));
        }
        out.push(SystemIndices { system_id: small(s, "solar_system_id").ok_or_else(|| bad("solar_system_id"))?, indices });
    }
    Ok(out)
}

fn rows(body: &str, what: &str) -> Result<Vec<Value>, Error> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Shape(format!("{what}: not JSON: {e}")))?;
    match v {
        Value::Array(a) => Ok(a),
        _ => Err(Error::Shape(format!("{what}: not a list"))),
    }
}

/// a number that is there, a finite one; a missing or null one is none, as `x ?? y` in eve's code reads it
fn num(o: &Value, k: &str) -> Option<f64> {
    o.get(k)?.as_f64().filter(|x| x.is_finite())
}

/// `/incursions/`
pub fn parse_incursions(body: &str) -> Result<Vec<Incursion>, Error> {
    let mut out = Vec::new();
    for (i, r) in rows(body, "incursions")?.iter().enumerate() {
        let bad = |f: &str| shape("incursions", i, f);
        let infested = r.get("infested_solar_systems").and_then(Value::as_array).ok_or_else(|| bad("infested_solar_systems"))?;
        let mut systems = Vec::with_capacity(infested.len());
        for x in infested {
            systems.push(x.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad("infested_solar_systems"))?);
        }
        out.push(Incursion {
            constellation_id: small(r, "constellation_id").ok_or_else(|| bad("constellation_id"))?,
            faction_id: small(r, "faction_id").ok_or_else(|| bad("faction_id"))?,
            has_boss: r.get("has_boss").and_then(Value::as_bool).ok_or_else(|| bad("has_boss"))?,
            infested: systems,
            influence: num(r, "influence").ok_or_else(|| bad("influence"))?,
            staging_id: small(r, "staging_solar_system_id").ok_or_else(|| bad("staging_solar_system_id"))?,
            state: r.get("state").and_then(Value::as_str).ok_or_else(|| bad("state"))?.to_string(),
        });
    }
    Ok(out)
}

/// `/fw/systems/`
pub fn parse_fw_systems(body: &str) -> Result<Vec<FwSystem>, Error> {
    let mut out = Vec::new();
    for (i, r) in rows(body, "fw systems")?.iter().enumerate() {
        let bad = |f: &str| shape("fw systems", i, f);
        out.push(FwSystem {
            system_id: small(r, "solar_system_id").ok_or_else(|| bad("solar_system_id"))?,
            contested: r.get("contested").and_then(Value::as_str).ok_or_else(|| bad("contested"))?.to_string(),
            owner: small(r, "owner_faction_id"),
            occupier: small(r, "occupier_faction_id"),
            victory_points: num(r, "victory_points").unwrap_or(0.0),
            threshold: num(r, "victory_points_threshold").unwrap_or(0.0),
        });
    }
    Ok(out)
}

/// `/fw/stats/`: the tallies are nested (`kills.last_week`) in what ESI sends and flat in what eve's types declare; either is read, the
/// nested one first
pub fn parse_fw_stats(body: &str) -> Result<Vec<FwStat>, Error> {
    let mut out = Vec::new();
    for (i, r) in rows(body, "fw stats")?.iter().enumerate() {
        let bad = |f: &str| shape("fw stats", i, f);
        let nested = |group: &str| r.get(group).and_then(|g| num(g, "last_week"));
        out.push(FwStat {
            faction_id: small(r, "faction_id").ok_or_else(|| bad("faction_id"))?,
            pilots: num(r, "pilots").unwrap_or(0.0),
            systems_controlled: num(r, "systems_controlled").unwrap_or(0.0),
            kills_last_week: nested("kills").or_else(|| num(r, "kills_last_week")).unwrap_or(0.0),
            victory_points_last_week: nested("victory_points").or_else(|| num(r, "victory_points_last_week")).unwrap_or(0.0),
        });
    }
    Ok(out)
}

fn id_of(v: &Value, key: &str) -> Option<u64> {
    v.get(key).and_then(Value::as_u64)
}

fn opt_id(v: &Value, key: &str) -> Result<Option<u64>, ()> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(x) => x.as_u64().map(Some).ok_or(()),
    }
}

/// `/universe/ids/`: an object of lists, one for each kind of thing that the names turned out to be; `{}` when none of them was anything
pub fn parse_universe_ids(body: &str) -> Result<Ids, Error> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Shape(format!("ids: {e}")))?;
    let Some(obj) = v.as_object() else { return Err(Error::Shape("ids: not an object".into())) };
    let mut kinds = Vec::new();
    for (kind, list) in obj {
        let Some(list) = list.as_array() else { return Err(Error::Shape(format!("ids.{kind}: not a list"))) };
        let mut found = Vec::with_capacity(list.len());
        for (i, r) in list.iter().enumerate() {
            let (Some(id), Some(name)) = (id_of(r, "id"), r.get("name").and_then(Value::as_str)) else {
                return Err(shape(&format!("ids.{kind}"), i, "id or name"));
            };
            found.push(NamedId { id, name: name.to_string() });
        }
        kinds.push((kind.clone(), found));
    }
    Ok(Ids { kinds })
}

/// `/characters/affiliation/`: one row for each pilot asked about
pub fn parse_affiliations(body: &str) -> Result<Vec<Affiliation>, Error> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Shape(format!("affiliation: {e}")))?;
    let Some(list) = v.as_array() else { return Err(Error::Shape("affiliation: not a list".into())) };
    list.iter()
        .enumerate()
        .map(|(i, r)| {
            let (Some(character_id), Some(corporation_id)) = (id_of(r, "character_id"), id_of(r, "corporation_id")) else {
                return Err(shape("affiliation", i, "character_id or corporation_id"));
            };
            let alliance_id = opt_id(r, "alliance_id").map_err(|()| shape("affiliation", i, "alliance_id"))?;
            let faction_id = opt_id(r, "faction_id").map_err(|()| shape("affiliation", i, "faction_id"))?;
            Ok(Affiliation { character_id, corporation_id, alliance_id, faction_id })
        })
        .collect()
}

/// `/universe/names/`: one row for each id asked about
pub fn parse_names(body: &str) -> Result<Vec<Named>, Error> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Shape(format!("names: {e}")))?;
    let Some(list) = v.as_array() else { return Err(Error::Shape("names: not a list".into())) };
    list.iter()
        .enumerate()
        .map(|(i, r)| {
            let (Some(id), Some(category), Some(name)) = (id_of(r, "id"), r.get("category").and_then(Value::as_str), r.get("name").and_then(Value::as_str))
            else {
                return Err(shape("names", i, "id, category or name"));
            };
            Ok(Named { category: category.to_string(), id, name: name.to_string() })
        })
        .collect()
}

/// `/characters/{id}/`
pub fn parse_character(body: &str) -> Result<Character, Error> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Shape(format!("character: {e}")))?;
    let (Some(name), Some(corporation_id)) = (v.get("name").and_then(Value::as_str), id_of(&v, "corporation_id")) else {
        return Err(shape("character", 0, "name or corporation_id"));
    };
    let security_status = match v.get("security_status") {
        None | Some(Value::Null) => None,
        Some(x) => Some(x.as_f64().filter(|s| s.is_finite() && (-10.0..=10.0).contains(s)).ok_or_else(|| shape("character", 0, "security_status"))?),
    };
    Ok(Character {
        name: name.to_string(),
        corporation_id,
        alliance_id: opt_id(&v, "alliance_id").map_err(|()| shape("character", 0, "alliance_id"))?,
        faction_id: opt_id(&v, "faction_id").map_err(|()| shape("character", 0, "faction_id"))?,
        security_status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: &str = r#"{"duration":90,"is_buy_order":false,"issued":"2026-12-20T10:00:00Z","location_id":60003760,"min_volume":1,"order_id":7,"price":5.25,"range":"region","system_id":30000142,"type_id":34,"volume_remain":10,"volume_total":20}"#;

    #[test]
    fn a_row_is_read_whole() {
        let o = &parse_orders(&format!("[{ROW}]")).unwrap()[0];
        assert_eq!((o.order_id, o.type_id, o.location_id, o.system_id), (7, 34, 60003760, Some(30000142)));
        assert_eq!((o.price, o.volume_remain, o.volume_total, o.min_volume, o.is_buy_order, o.duration), (5.25, 10, 20, 1, false, 90));
        assert_eq!((o.issued.as_str(), o.range.as_str()), ("2026-12-20T10:00:00Z", "region"));
        assert!(parse_orders("[]").unwrap().is_empty(), "an empty book is a book");
    }

    /// serde_json's default float parser can land one step from the double a 17-digit literal names; a price must be the price
    #[test]
    fn a_price_is_the_double_its_digits_name() {
        for text in ["16436268260126.143", "0.014499999999999999", "0.10074999999999999", "5.01", "1234567.89"] {
            let want: f64 = text.parse().unwrap();
            let row = ROW.replace("5.25", text);
            assert_eq!(parse_orders(&format!("[{row}]")).unwrap()[0].price, want, "{text}");
        }
    }

    #[test]
    fn a_missing_system_is_none_and_the_other_gaps_are_refused() {
        let no_system = ROW.replace(r#""system_id":30000142,"#, "");
        assert_eq!(parse_orders(&format!("[{no_system}]")).unwrap()[0].system_id, None);
        for field in
            ["duration", "is_buy_order", "issued", "location_id", "min_volume", "order_id", "price", "range", "type_id", "volume_remain", "volume_total"]
        {
            let key = format!("\"{field}\"");
            let renamed = ROW.replace(&key, &format!("\"{field}_x\""));
            let err = parse_orders(&format!("[{ROW},{renamed}]")).unwrap_err().to_string();
            assert!(err.contains("orders[1]") && err.contains(field), "{field}: {err}");
        }
    }

    #[test]
    fn what_is_not_a_book_is_refused() {
        for body in ["", "null", "{}", r#"{"error":"Requested page does not exist!"}"#, "[1]", "[null]", "<html>", r#"[{"order_id":"7"}]"#] {
            assert!(parse_orders(body).is_err(), "{body:?}");
        }
        for bad in [r#""price":-1"#, r#""price":"5""#, r#""volume_remain":-3"#, r#""volume_remain":1.5"#, r#""type_id":99999999999"#, r#""is_buy_order":0"#] {
            let key = bad.split(':').next().unwrap();
            let start = ROW.find(key).unwrap();
            let end = start + ROW[start..].find([',', '}']).unwrap();
            let row = format!("{}{}{}", &ROW[..start], bad, &ROW[end..]);
            assert!(parse_orders(&format!("[{row}]")).is_err(), "{row}");
        }
    }

    #[test]
    fn a_history_is_read_and_checked() {
        let day = r#"{"average":5.1,"date":"2026-12-25","highest":5.5,"lowest":4.9,"order_count":120,"volume":1000000}"#;
        let h = parse_history(&format!("[{day}]")).unwrap();
        assert_eq!((h[0].date.as_str(), h[0].average, h[0].highest, h[0].lowest, h[0].order_count, h[0].volume), ("2026-12-25", 5.1, 5.5, 4.9, 120, 1_000_000));
        assert!(parse_history("[]").unwrap().is_empty());
        assert!(parse_history(&day.replace("average", "mean").to_string()).is_err());
        assert!(parse_history(&format!("[{}]", day.replace("average", "mean"))).is_err());
        assert!(parse_history("{}").is_err());
    }

    #[test]
    fn prices_are_read_and_a_missing_price_is_not_a_zero() {
        let rows = parse_prices(r#"[{"adjusted_price":5.5,"average_price":6.25,"type_id":34},{"adjusted_price":100,"type_id":35},{"type_id":36},{"average_price":null,"adjusted_price":0,"type_id":37}]"#).unwrap();
        assert_eq!(rows[0], PriceRow { type_id: 34, adjusted: Some(5.5), average: Some(6.25) });
        assert_eq!(rows[1], PriceRow { type_id: 35, adjusted: Some(100.0), average: None });
        assert_eq!(rows[2], PriceRow { type_id: 36, adjusted: None, average: None });
        assert_eq!(rows[3], PriceRow { type_id: 37, adjusted: Some(0.0), average: None });
        assert!(parse_prices("[]").unwrap().is_empty());
        for bad in [
            "{}",
            "null",
            r#"[{"adjusted_price":1}]"#,
            r#"[{"type_id":34,"adjusted_price":"5"}]"#,
            r#"[{"type_id":34,"average_price":-1}]"#,
            r#"[{"type_id":-34}]"#,
        ] {
            assert!(parse_prices(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn indices_are_read_by_activity() {
        let body = r#"[{"cost_indices":[{"activity":"manufacturing","cost_index":0.0314},{"activity":"reaction","cost_index":0.0001}],"solar_system_id":30000142},{"cost_indices":[],"solar_system_id":30000144}]"#;
        let s = parse_industry_systems(body).unwrap();
        assert_eq!(
            (s[0].system_id, s[0].index("manufacturing"), s[0].index("reaction"), s[0].index("invention")),
            (30000142, Some(0.0314), Some(0.0001), None)
        );
        assert_eq!((s[1].system_id, s[1].indices.len()), (30000144, 0));
        for bad in [
            "{}",
            r#"[{"solar_system_id":1}]"#,
            r#"[{"solar_system_id":1,"cost_indices":[{"activity":"x"}]}]"#,
            r#"[{"solar_system_id":1,"cost_indices":[{"cost_index":1}]}]"#,
            r#"[{"cost_indices":[]}]"#,
        ] {
            assert!(parse_industry_systems(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn incursions_are_read_and_a_row_that_lacks_a_field_is_refused() {
        let body = r#"[{"constellation_id":20000017,"faction_id":500019,"has_boss":true,"infested_solar_systems":[30000119,30000120],"influence":0.5,"staging_solar_system_id":30000119,"state":"mobilizing","type":"Incursion"}]"#;
        let i = parse_incursions(body).unwrap();
        assert_eq!(
            i,
            [Incursion {
                constellation_id: 20000017,
                faction_id: 500019,
                has_boss: true,
                infested: vec![30000119, 30000120],
                influence: 0.5,
                staging_id: 30000119,
                state: "mobilizing".into()
            }]
        );
        assert!(parse_incursions("[]").unwrap().is_empty());
        for bad in [
            "{}",
            "null",
            "not json",
            r#"[{"faction_id":1,"has_boss":true,"infested_solar_systems":[],"influence":0,"staging_solar_system_id":1,"state":"x"}]"#,
            r#"[{"constellation_id":1,"faction_id":1,"infested_solar_systems":[],"influence":0,"staging_solar_system_id":1,"state":"x"}]"#,
            r#"[{"constellation_id":1,"faction_id":1,"has_boss":false,"infested_solar_systems":"all","influence":0,"staging_solar_system_id":1,"state":"x"}]"#,
            r#"[{"constellation_id":1,"faction_id":1,"has_boss":false,"infested_solar_systems":[-1],"influence":0,"staging_solar_system_id":1,"state":"x"}]"#,
            r#"[{"constellation_id":1,"faction_id":1,"has_boss":false,"infested_solar_systems":[],"influence":null,"staging_solar_system_id":1,"state":"x"}]"#,
            r#"[{"constellation_id":1,"faction_id":1,"has_boss":false,"infested_solar_systems":[],"influence":0,"state":"x"}]"#,
            r#"[{"constellation_id":1,"faction_id":1,"has_boss":false,"infested_solar_systems":[],"influence":0,"staging_solar_system_id":1}]"#,
        ] {
            assert!(parse_incursions(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn fw_systems_are_read_and_what_may_be_missing_counts_as_none() {
        let body = r#"[{"contested":"contested","occupier_faction_id":500003,"owner_faction_id":500001,"solar_system_id":30002957,"victory_points":900,"victory_points_threshold":75000},
            {"contested":"uncontested","solar_system_id":30000001}]"#;
        let s = parse_fw_systems(body).unwrap();
        assert_eq!(
            s[0],
            FwSystem {
                system_id: 30002957,
                contested: "contested".into(),
                owner: Some(500001),
                occupier: Some(500003),
                victory_points: 900.0,
                threshold: 75000.0
            }
        );
        assert_eq!((s[1].owner, s[1].occupier, s[1].victory_points, s[1].threshold), (None, None, 0.0, 0.0));
        for bad in [
            "{}",
            r#"[{"contested":"contested"}]"#,
            r#"[{"solar_system_id":1}]"#,
            r#"[{"solar_system_id":-1,"contested":"x"}]"#,
            r#"[{"solar_system_id":1,"contested":5}]"#,
        ] {
            assert!(parse_fw_systems(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn fw_stats_are_read_nested_or_flat_and_the_nested_ones_win() {
        let body = r#"[{"faction_id":500001,"kills":{"last_week":1873,"total":9,"yesterday":3},"pilots":57456,"systems_controlled":64,"victory_points":{"last_week":931142}},
            {"faction_id":500002,"kills_last_week":7,"victory_points_last_week":8,"pilots":1},
            {"faction_id":500003,"kills":{"last_week":5},"kills_last_week":7},
            {"faction_id":500004,"kills":{"last_week":null},"kills_last_week":7},
            {"faction_id":500010}]"#;
        let s = parse_fw_stats(body).unwrap();
        let t = |i: usize| (s[i].kills_last_week, s[i].victory_points_last_week, s[i].pilots, s[i].systems_controlled);
        assert_eq!(t(0), (1873.0, 931142.0, 57456.0, 64.0));
        assert_eq!(t(1), (7.0, 8.0, 1.0, 0.0), "flat tallies are read too");
        assert_eq!(t(2).0, 5.0, "the nested one wins");
        assert_eq!(t(3).0, 7.0, "a null one falls back to the flat one, as `??` does");
        assert_eq!(t(4), (0.0, 0.0, 0.0, 0.0));
        for bad in ["{}", r#"[{"pilots":1}]"#, r#"[{"faction_id":"x"}]"#] {
            assert!(parse_fw_stats(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ids_affiliations_names_and_sheets_are_read_and_checked() {
        let ids = parse_universe_ids(r#"{"characters":[{"id":2112000001,"name":"Alice"}],"agents":[]}"#).unwrap();
        assert_eq!(ids.kind("characters"), [NamedId { id: 2112000001, name: "Alice".into() }]);
        assert!(ids.kind("agents").is_empty() && ids.kind("systems").is_empty());
        assert_eq!(parse_universe_ids("{}").unwrap(), Ids::default());
        for bad in [
            "[]",
            "null",
            r#"{"characters":{}}"#,
            r#"{"characters":[{"id":1}]}"#,
            r#"{"characters":[{"name":"x"}]}"#,
            r#"{"characters":[{"id":-1,"name":"x"}]}"#,
            r#"{"error":"x"}"#,
        ] {
            assert!(parse_universe_ids(bad).is_err(), "{bad}");
        }

        let aff = parse_affiliations(
            r#"[{"character_id":1,"corporation_id":2,"alliance_id":3,"faction_id":4},{"character_id":5,"corporation_id":6,"alliance_id":null}]"#,
        )
        .unwrap();
        assert_eq!(aff[0], Affiliation { character_id: 1, corporation_id: 2, alliance_id: Some(3), faction_id: Some(4) });
        assert_eq!(aff[1], Affiliation { character_id: 5, corporation_id: 6, alliance_id: None, faction_id: None });
        for bad in [
            "{}",
            r#"[{"character_id":1}]"#,
            r#"[{"corporation_id":1}]"#,
            r#"[{"character_id":1,"corporation_id":2,"alliance_id":"x"}]"#,
            r#"[{"character_id":1,"corporation_id":2,"faction_id":-1}]"#,
        ] {
            assert!(parse_affiliations(bad).is_err(), "{bad}");
        }

        let n = parse_names(r#"[{"category":"corporation","id":9,"name":"Corp"}]"#).unwrap();
        assert_eq!(n[0], Named { category: "corporation".into(), id: 9, name: "Corp".into() });
        for bad in ["{}", r#"[{"id":9,"name":"x"}]"#, r#"[{"category":"x","name":"x"}]"#, r#"[{"category":"x","id":9}]"#] {
            assert!(parse_names(bad).is_err(), "{bad}");
        }

        let c = parse_character(r#"{"name":"Alice","corporation_id":7,"security_status":-9.99,"birthday":"x"}"#).unwrap();
        assert_eq!((c.name.as_str(), c.corporation_id, c.alliance_id, c.security_status), ("Alice", 7, None, Some(-9.99)));
        assert_eq!(parse_character(r#"{"name":"Alice","corporation_id":7}"#).unwrap().security_status, None, "none given is none, not zero");
        assert_eq!(parse_character(r#"{"name":"Alice","corporation_id":7,"security_status":null}"#).unwrap().security_status, None);
        for bad in [
            "[]",
            r#"{"corporation_id":7}"#,
            r#"{"name":"A"}"#,
            r#"{"name":"A","corporation_id":7,"security_status":11}"#,
            r#"{"name":"A","corporation_id":7,"security_status":"1"}"#,
            r#"{"name":"A","corporation_id":7,"alliance_id":"x"}"#,
        ] {
            assert!(parse_character(bad).is_err(), "{bad}");
        }
    }
}
