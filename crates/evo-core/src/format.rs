//! How eve.xcy.cx writes numbers (`src/lib/format.ts`): isk, compact isk, counts, percentages, rates and durations.
//!
//! The web page uses `toFixed` and `toLocaleString("en-US")`, which round differently from each other and from Rust's `format!`:
//! `toFixed` rounds the exact value of the double, a tie going up; the locale formatter rounds the shortest decimal that reads back as
//! the same double, half away from zero. Both are done here by hand, and `tests/parity.rs` replays what eve's own code printed for a few
//! thousand numbers, the awkward ones (`1.005`, `0.125`, `999_960`, `-0.001`, `1e21`) included.

/// `Math.round`: ties go toward +infinity
fn js_round(x: f64) -> f64 {
    let r = x.round();
    if x < 0.0 && (r - x).abs() == 0.5 { r + 1.0 } else { r }
}

/// `String(x)` for a number
fn js_string(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let a = x.abs();
    if !(1e-6..1e21).contains(&a) {
        // `1.5e22` in Rust, `1.5e+22` in JavaScript
        let s = format!("{x:e}");
        return match s.split_once('e') {
            Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
            _ => s,
        };
    }
    format!("{x}")
}

/// adds one in the last place of a string of digits with a decimal point after `int_len` of them
fn bump(digits: &str) -> String {
    let mut d: Vec<u8> = digits.bytes().collect();
    let mut i = d.len();
    loop {
        if i == 0 {
            d.insert(0, b'1');
            break;
        }
        i -= 1;
        if d[i] == b'9' {
            d[i] = b'0';
        } else {
            d[i] += 1;
            break;
        }
    }
    String::from_utf8(d).unwrap_or_default()
}

/// `x.toFixed(digits)` for a finite `x`: the nearest decimal to the exact value, a tie going to the larger magnitude
pub fn to_fixed(x: f64, digits: usize) -> String {
    let neg = x < 0.0;
    let a = x.abs();
    let body = if a >= 1e21 {
        js_string(a)
    } else {
        let exact = format!("{a:.120}");
        let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
        let (keep, rest) = frac.split_at(digits.min(frac.len()));
        if rest.starts_with('5') && rest[1..].bytes().all(|b| b == b'0') {
            // an exact tie: Rust would go to the even digit
            let all = bump(&format!("{int}{keep}"));
            let (i, f) = all.split_at(all.len() - keep.len());
            if keep.is_empty() { i.to_string() } else { format!("{i}.{f}") }
        } else {
            format!("{a:.digits$}")
        }
    };
    if neg { format!("-{body}") } else { body }
}

/// `n.toLocaleString("en-US", { maximumFractionDigits })`: grouped by thousands, at most `max` decimals, none of them a trailing zero
fn locale(n: f64, max: usize) -> String {
    let shortest = format!("{}", n.abs());
    let (int, frac) = shortest.split_once('.').unwrap_or((&shortest, ""));
    let (mut int, mut frac) = (int.to_string(), frac.to_string());
    if frac.len() > max {
        let up = frac.as_bytes()[max] >= b'5';
        frac.truncate(max);
        if up {
            let all = bump(&format!("{int}{frac}"));
            let (i, f) = all.split_at(all.len() - frac.len());
            (int, frac) = (i.to_string(), f.to_string());
        }
    }
    let frac = frac.trim_end_matches('0');
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let sign = if n.is_sign_negative() { "-" } else { "" };
    if frac.is_empty() { format!("{sign}{grouped}") } else { format!("{sign}{grouped}.{frac}") }
}

fn finite(n: Option<f64>) -> Option<f64> {
    n.filter(|x| x.is_finite())
}

/// how many decimals a unit's mantissa gets: the digits asked for, but the thousands tier rounds to whole units from a hundred thousand up
type Decimals = fn(f64, usize) -> usize;

/// compact isk: `1.23M`, `45.6K`, `812`. `None` and anything not finite is a dash
pub fn isk(n: Option<f64>, digits: usize) -> String {
    let Some(n) = finite(n) else { return "—".into() };
    let a = n.abs();
    // the sign goes on the finished text, and not at all when that text is a zero
    let out = |body: String| {
        let (head, unit) = match body.char_indices().find(|(_, c)| matches!(c, 'T' | 'B' | 'M' | 'K')) {
            Some((i, _)) => body.split_at(i),
            None => (body.as_str(), ""),
        };
        let zero =
            unit.len() <= 1 && head.strip_prefix('0').is_some_and(|r| r.is_empty() || (r.starts_with('.') && r[1..].bytes().all(|b| b == b'0') && r.len() > 1));
        if n < 0.0 && !zero { format!("-{body}") } else { body }
    };
    let tiers: [(f64, &str, Decimals); 4] =
        [(1e12, "T", |_, d| d), (1e9, "B", |_, d| d), (1e6, "M", |_, d| d), (1e3, "K", |a, _| if a >= 1e5 { 0 } else { 1 })];
    for (i, (div, suffix, dg)) in tiers.iter().enumerate() {
        if a < *div {
            continue;
        }
        let s = to_fixed(a / div, dg(a, digits));
        if s.parse::<f64>().unwrap_or(0.0) >= 1000.0 && i > 0 {
            let (d2, s2, g2) = tiers[i - 1];
            return out(format!("{}{s2}", to_fixed(a / d2, g2(a, digits))));
        }
        return out(format!("{s}{suffix}"));
    }
    let s = to_fixed(a, if a >= 100.0 { 0 } else { 2 });
    if s.parse::<f64>().unwrap_or(0.0) >= 1000.0 {
        return out(format!("{}K", to_fixed(a / 1e3, 2)));
    }
    out(s)
}

/// isk to the cent with thousands separators: `1,234,567.89`
pub fn isk_full(n: Option<f64>) -> String {
    let Some(n) = finite(n) else { return "—".into() };
    // a value that rounds to nothing is "0", never "-0"
    let r = js_round(n * 100.0) / 100.0;
    locale(if r == 0.0 { 0.0 } else { n }, 2)
}

/// a whole-number-ish count: `1,234,568`; up to three decimals when it has them
pub fn num(n: Option<f64>) -> String {
    let Some(n) = finite(n) else { return "—".into() };
    locale(if js_round(n) == 0.0 { 0.0 } else { n }, 3)
}

/// m³: a volume under 100 keeps its decimals
pub fn vol(n: Option<f64>) -> String {
    let Some(n) = finite(n) else { return "—".into() };
    if n >= 100.0 {
        return num(Some(n));
    }
    locale(
        n,
        if n >= 10.0 {
            1
        } else if n >= 1.0 {
            2
        } else {
            4
        },
    )
}

/// a count sized for a tile: whole up to ten million, then compact
pub fn units(n: Option<f64>) -> String {
    let Some(x) = finite(n) else { return "—".into() };
    if x.abs() >= 1e7 { isk(n, 2) } else { num(n) }
}

/// a fraction as a percentage: `12.3%`
pub fn pct(n: Option<f64>, digits: usize) -> String {
    let Some(n) = finite(n) else { return "—".into() };
    let s = to_fixed(n * 100.0, digits);
    let zero = s.parse::<f64>().unwrap_or(1.0) == 0.0;
    format!("{}%", if zero { s.replace('-', "") } else { s })
}

/// a fee rate as eve states it: up to three decimals, no trailing zeros (`3.375%`, `7.5%`, `3%`)
pub fn rate(r: Option<f64>) -> String {
    let Some(r) = finite(r) else { return "—".into() };
    let x: f64 = to_fixed(r * 100.0, 3).parse().unwrap_or(0.0);
    format!("{}%", js_string(x))
}

/// a span in seconds, as `2d 3h 4m`, `3h 4m 5s`, `4m 5s` or `5s`
pub fn dur_long(sec: f64) -> String {
    if !sec.is_finite() || sec < 0.0 {
        return "—".into();
    }
    let d = (sec / 86400.0).floor();
    let h = ((sec % 86400.0) / 3600.0).floor();
    let m = ((sec % 3600.0) / 60.0).floor();
    let s = (sec % 60.0).floor();
    if d > 0.0 {
        format!("{d}d {h}h {m}m")
    } else if h > 0.0 {
        format!("{h}h {m}m {s}s")
    } else if m > 0.0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}
