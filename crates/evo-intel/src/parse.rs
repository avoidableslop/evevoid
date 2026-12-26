//! The three parsers and the sniffer of `src/lib/eve/intel.ts`.

use std::collections::HashSet;

use crate::js::{is_space, is_terminator, len16, lines, trim};

/// the longest line the spaced form of a scan row is looked for in. eve's regular expression backtracks without a bound and would hang
/// on a long enough line; a scan row is never this long, so a longer line is not one.
pub const MAX_ROW: usize = 2000;

/// which of the three pastes a text looks like
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paste {
    Local,
    Dscan,
    Sigs,
    Unknown,
}

impl Paste {
    /// the word eve uses
    pub fn id(self) -> &'static str {
        match self {
            Paste::Local => "local",
            Paste::Dscan => "dscan",
            Paste::Sigs => "sigs",
            Paste::Unknown => "unknown",
        }
    }
}

/// `/^(?:\[\s*[^\]]+\]\s*)?(.+?)$/` on a line with no line end in it: what follows a `[ stamp ]` if there is one, else the whole line,
/// and nothing when what is left is empty or holds a line terminator (`.` stops at those). The stamp is taken when it leaves
/// something behind; a line that is only a stamp is a name.
fn after_stamp(line: &str) -> Option<&str> {
    let usable = |s: &str| !s.is_empty() && !s.chars().any(is_terminator);
    if let Some(rest) = line.strip_prefix('[')
        && let Some(close) = rest.find(']')
        && close > 0
    {
        let tail = rest[close + 1..].trim_start_matches(is_space);
        if usable(tail) {
            return Some(tail);
        }
    }
    usable(line).then_some(line)
}

/// the speaker of a chat line: `name > message` keeps the name (a name cannot hold a `>`)
fn speaker(line: &str) -> String {
    let Some(m) = after_stamp(line) else { return String::new() };
    // `.replace(/^>\s*/, "")`
    let m = m.strip_prefix('>').map_or(m, |r| r.trim_start_matches(is_space));
    // `.split(/\s>\s?/)[0]`: up to the first white space that is followed by a `>`
    let cut = m.char_indices().find_map(|(i, c)| (is_space(c) && m[i + c.len_utf8()..].starts_with('>')).then_some(i)).unwrap_or(m.len());
    trim(&m[..cut]).to_string()
}

/// `/^\d+:/`: a time of day at the head of a line is not a name
fn starts_with_clock(s: &str) -> bool {
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && s.as_bytes().get(digits) == Some(&b':')
}

/// a local paste, as pilot names: one per line, chat formatting stripped, each name once, in the order they came
pub fn parse_local(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in lines(text) {
        let line = trim(raw);
        if line.is_empty() {
            continue;
        }
        let name = speaker(line);
        let n = len16(&name);
        if (3..=64).contains(&n) && !starts_with_clock(&name) && seen.insert(name.clone()) {
            out.push(name);
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DscanRow {
    pub name: String,
    pub type_name: String,
    pub distance: String,
}

/// whether `c[p..]` is a distance and nothing else: `/^[\d.,]+\s*(?:km|AU|m)$/i` (the letters in ASCII case only, as JavaScript folds them)
fn distance(c: &[char], p: usize) -> bool {
    let tail = &c[p..];
    ["km", "au", "m"].iter().any(|unit| {
        let u: Vec<char> = unit.chars().collect();
        tail.len() > u.len() && tail[tail.len() - u.len()..].iter().zip(&u).all(|(a, b)| a.to_ascii_lowercase() == *b) && {
            let body = &tail[..tail.len() - u.len()];
            let digits = body.iter().take_while(|ch| ch.is_ascii_digit() || **ch == '.' || **ch == ',').count();
            digits > 0 && body[digits..].iter().all(|ch| is_space(*ch))
        }
    })
}

/// `/^(.+?)\s{2,}(.+?)(?:\s{2,}([\d.,]+\s*(?:km|AU|m)))?$/i`, tried in the order a backtracking engine tries it: the first column as
/// short as it can be, then the longest run of spaces, then the second column as short as it can be, then the distance if one fits
/// to the end of the line
fn spaced(line: &str) -> Option<DscanRow> {
    let c: Vec<char> = line.chars().collect();
    let n = c.len();
    if n > MAX_ROW {
        return None;
    }
    // runs[i]: how many characters of white space start at i
    let mut runs = vec![0usize; n + 1];
    for i in (0..n).rev() {
        if is_space(c[i]) {
            runs[i] = runs[i + 1] + 1;
        }
    }
    let ends_in_distance: Vec<bool> = (0..=n).map(|p| p < n && distance(&c, p)).collect();
    let first_end = c.iter().position(|ch| is_terminator(*ch)).unwrap_or(n);
    let text = |a: usize, b: usize| c[a..b].iter().collect::<String>();
    for end1 in 1..=first_end {
        for gap in (2..=runs[end1]).rev() {
            let start2 = end1 + gap;
            let mut end2 = start2 + 1;
            while end2 <= n {
                if is_terminator(c[end2 - 1]) {
                    break;
                }
                // the distance after at least two spaces, if the line ends in one; else the line must end here
                if runs[end2] >= 2 && ends_in_distance[end2 + runs[end2]] {
                    return Some(DscanRow { name: text(0, end1), type_name: text(start2, end2), distance: text(end2 + runs[end2], n) });
                }
                if end2 == n {
                    return Some(DscanRow { name: text(0, end1), type_name: text(start2, end2), distance: String::new() });
                }
                end2 += 1;
            }
        }
    }
    None
}

/// a directional scan paste: tab-separated name, type and distance, or the same in columns of two or more spaces
pub fn parse_dscan(text: &str) -> Vec<DscanRow> {
    let mut rows = Vec::new();
    for raw in lines(text) {
        let line = trim(raw);
        if line.is_empty() {
            continue;
        }
        let cells: Vec<&str> = line.split('\t').map(trim).collect();
        if cells.len() >= 2 {
            rows.push(DscanRow { name: cells[0].to_string(), type_name: cells[1].to_string(), distance: cells.get(2).copied().unwrap_or("").to_string() });
        } else if let Some(row) = spaced(line) {
            rows.push(row);
        }
    }
    rows
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SigRow {
    pub code: String,
    pub name: String,
    pub kind: String,
    pub strength: String,
}

/// `/^[A-Z]{3}-\d{3}$/i`, in ASCII
fn is_sig_code(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[..3].iter().all(u8::is_ascii_alphabetic) && b[3] == b'-' && b[4..].iter().all(u8::is_ascii_digit)
}

/// a probe-scan paste: the rows whose first cell is a signature code like `ABC-123`
pub fn parse_sigs(text: &str) -> Vec<SigRow> {
    let mut rows = Vec::new();
    for raw in lines(text) {
        let cells: Vec<&str> = raw.split('\t').map(trim).collect();
        if is_sig_code(cells[0]) {
            let cell = |i: usize| cells.get(i).copied().unwrap_or("").to_string();
            rows.push(SigRow { code: cells[0].to_ascii_uppercase(), name: cell(1), kind: cell(2), strength: cell(3) });
        }
    }
    rows
}

/// which paste a text looks like: signature codes on half the lines, tabs on three in five, else a local list
pub fn sniff_paste(text: &str) -> Paste {
    let lines: Vec<&str> = lines(trim(text)).into_iter().filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return Paste::Unknown;
    }
    let total = lines.len() as f64;
    let tabbed = lines.iter().filter(|l| l.contains('\t')).count() as f64;
    let sig_like = lines
        .iter()
        .filter(|l| {
            let t = trim(l);
            let b = t.as_bytes();
            b.len() >= 7 && b[..3].iter().all(u8::is_ascii_alphabetic) && b[3] == b'-' && b[4..7].iter().all(u8::is_ascii_digit)
        })
        .count() as f64;
    if sig_like > 0.0 && sig_like >= total * 0.5 {
        Paste::Sigs
    } else if tabbed >= total * 0.6 {
        Paste::Dscan
    } else {
        Paste::Local
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn a_distance_is_digits_then_a_unit_and_nothing_else() {
        for ok in ["12 km", "1.5 AU", "3,000 m", "100KM", "2au", "7M", "1,2.3  m"] {
            assert!(distance(&chars(ok), 0), "{ok}");
        }
        for no in [" km", "km", "12", "12 k", "12 kmm", "a12 km", "12 km x", "- m", "12\u{85}km", "12 \u{212a}m"] {
            assert!(!distance(&chars(no), 0), "{no}");
        }
        assert!(distance(&chars("x 5 m"), 2), "from where it is asked");
    }

    #[test]
    fn a_line_longer_than_any_scan_row_is_not_one() {
        let row = |pad: usize| format!("{}  Rifter  1 km", "a".repeat(pad));
        assert!(spaced(&row(MAX_ROW - 14)).is_some(), "right at the limit");
        assert_eq!(spaced(&row(MAX_ROW - 13)), None, "one over");
        assert_eq!(spaced(&"a ".repeat(MAX_ROW)), None);
    }

    #[test]
    fn a_stamp_with_nothing_after_it_is_a_name() {
        assert_eq!(parse_local("[12:00]"), ["[12:00]"]);
        assert_eq!(parse_local("[12:00] Alice"), ["Alice"]);
        assert_eq!(parse_local("[] Alice"), ["[] Alice"]);
    }
}
