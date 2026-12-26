//! The corners of JavaScript's numbers and text that eve's route code leans on.

/// `s.toUpperCase()`
pub fn upper(s: &str) -> String {
    s.to_uppercase()
}

/// `Math.round`: halves go toward positive infinity, and what is not a number stays what it is
pub fn round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `Math.max(a, b)`: a number that is not one makes the answer one too (Rust's `f64::max` would drop it)
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// `Math.min(a, b)`
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// `Math.hypot(a, b, c)` as V8 works it out, which is not what the C library's `hypot` gives, to the last digit: the largest is divided out,
/// the squares of the three are added with Kahan's correction, and the root is scaled back
pub fn hypot3(a: f64, b: f64, c: f64) -> f64 {
    let abs = [a.abs(), b.abs(), c.abs()];
    let mut largest = 0.0_f64;
    let mut nan = false;
    for v in abs {
        if v.is_nan() {
            nan = true;
        } else if v > largest {
            largest = v;
        }
    }
    if largest == f64::INFINITY {
        return f64::INFINITY;
    }
    if nan {
        return f64::NAN;
    }
    if largest == 0.0 {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    let mut correction = 0.0_f64;
    for v in abs {
        let n = v / largest;
        let summand = n * n - correction;
        let preliminary = sum + summand;
        correction = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * largest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_sends_halves_up_and_keeps_what_is_not_a_number() {
        assert_eq!([2.5, 3.5, -2.5, -3.5, 0.5, -0.5, 0.499_999_999_999_999_94, 1e300].map(round), [3.0, 4.0, -2.0, -3.0, 1.0, 0.0, 0.0, 1e300]);
        assert!(round(f64::NAN).is_nan());
        assert_eq!(round(f64::INFINITY), f64::INFINITY);
    }

    #[test]
    fn a_number_that_is_not_one_wins_in_max_and_min() {
        assert!(max(0.0, f64::NAN).is_nan() && max(f64::NAN, 1.0).is_nan());
        assert!(min(1.0, f64::NAN).is_nan() && min(f64::NAN, 1.0).is_nan());
        assert_eq!((max(1.0, 2.0), max(2.0, 1.0), min(1.0, 2.0), min(2.0, 1.0)), (2.0, 2.0, 1.0, 1.0));
    }

    #[test]
    fn the_distance_of_a_three_four_five_and_the_odd_inputs() {
        assert_eq!(hypot3(3.0, 4.0, 0.0), 5.0);
        assert_eq!(hypot3(0.0, 0.0, 0.0), 0.0);
        assert_eq!(hypot3(-3.0, 0.0, -4.0), 5.0);
        assert_eq!(hypot3(f64::INFINITY, f64::NAN, 1.0), f64::INFINITY, "an infinite side wins over a missing one");
        assert!(hypot3(1.0, f64::NAN, 1.0).is_nan());
        assert!(hypot3(f64::NAN, 0.0, 0.0).is_nan());
    }
}
