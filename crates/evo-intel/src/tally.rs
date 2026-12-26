//! The counts the intel page puts above and beside its tables.

use std::collections::HashMap;

use crate::parse::DscanRow;

/// the most common values with how many times each came, most first, ties in the order they were first seen (as eve's `Map` and its
/// stable sort give them); a missing value is not counted
pub fn top_counts<'a>(values: impl IntoIterator<Item = Option<&'a str>>, n: usize) -> Vec<(String, usize)> {
    let mut order: Vec<&str> = Vec::new();
    let mut count: HashMap<&str, usize> = HashMap::new();
    for v in values.into_iter().flatten() {
        let c = count.entry(v).or_insert(0);
        if *c == 0 {
            order.push(v);
        }
        *c += 1;
    }
    let mut all: Vec<(String, usize)> = order.into_iter().map(|v| (v.to_string(), count[v])).collect();
    all.sort_by_key(|(_, c)| std::cmp::Reverse(*c));
    all.truncate(n);
    all
}

/// what a directional scan holds, by type: how many of each, most first (the page's own addition to eve's contact table)
pub fn by_type(rows: &[DscanRow]) -> Vec<(String, usize)> {
    top_counts(rows.iter().map(|r| Some(r.type_name.as_str())), usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_common_come_first_and_ties_keep_their_order() {
        let v = ["b", "a", "b", "c", "a", "d", "b"].map(Some);
        assert_eq!(top_counts(v, 3), [("b".to_string(), 3), ("a".to_string(), 2), ("c".to_string(), 1)]);
        assert_eq!(top_counts([None, Some("x"), None], 6), [("x".to_string(), 1)]);
        assert!(top_counts(std::iter::empty(), 6).is_empty());
        assert_eq!(top_counts(["q", "p"].map(Some), 6), [("q".to_string(), 1), ("p".to_string(), 1)], "a tie stays in the order it came");
    }

    #[test]
    fn a_scan_is_counted_by_type() {
        let row = |t: &str| DscanRow { name: "x".into(), type_name: t.into(), distance: String::new() };
        let rows = [row("Loki"), row("Rifter"), row("Loki"), row("Wreck"), row("Loki")];
        assert_eq!(by_type(&rows), [("Loki".to_string(), 3), ("Rifter".to_string(), 1), ("Wreck".to_string(), 1)]);
    }
}
