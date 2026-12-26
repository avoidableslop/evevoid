//! The two corners of JavaScript's number handling that eve's market code leans on.

/// `Math.round`: ties go toward +infinity, so -2.5 becomes -2 where Rust's `round` says -3
pub fn round(x: f64) -> f64 {
    let r = x.round();
    if x < 0.0 && (r - x).abs() == 0.5 { r + 1.0 } else { r }
}

/// `+x.toFixed(2)`: the nearest decimal with two places to the *exact* value of the double, a tie going to the larger number
/// (`format!` ties go to the even one, so a tie has to be found and settled by hand)
pub fn fixed2(x: f64) -> f64 {
    if !x.is_finite() || x < 0.0 {
        return format!("{x:.2}").parse().unwrap_or(x);
    }
    let exact = format!("{x:.120}");
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let (two, rest) = frac.split_at(2.min(frac.len()));
    let tie = rest.starts_with('5') && rest[1..].bytes().all(|b| b == b'0');
    if tie {
        let n: u128 = format!("{int}{two}").parse().unwrap_or(0) + 1;
        return format!("{n}e-2").parse().unwrap_or(x);
    }
    format!("{x:.2}").parse().unwrap_or(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_is_javascripts() {
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(-2.6), -3.0);
        assert_eq!(round(0.49999999999999994), 0.0);
        assert_eq!(round(12.5), 13.0);
    }

    #[test]
    fn fixed2_settles_a_tie_upward_and_leaves_the_rest_alone() {
        assert_eq!(fixed2(0.125), 0.13); // exactly 0.125: JavaScript gives 0.13, `format!` would give 0.12
        assert_eq!(fixed2(0.375), 0.38);
        assert_eq!(fixed2(1.005), 1.0); // the double is 1.00499999999999989..., so down
        assert_eq!(fixed2(8.345), 8.35); // 8.3450000000000006..., so up
        assert_eq!(fixed2(1234.5), 1234.5);
        assert_eq!(fixed2(999.9), 999.9);
    }
}
