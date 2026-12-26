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
}
