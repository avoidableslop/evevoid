//! The few helpers of eve's `damage.ts` the ship statistics lean on: pyfa's float cleaning, the range of a missile, the aggregated damage
//! reduction factor of a fighter.

use crate::dogma::js_round;

/// pyfa floatUnerr: round to 7 significant digits (eos/utils/float.py: keepDigits = dig // 2 = 7)
pub fn fu(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let f = 7.0 - v.abs().log10().ceil();
    let k = 10f64.powf(f.abs());
    if f >= 0.0 { js_round(v * k) / k } else { js_round(v / k) * k }
}

/// a missile's flight: speed, the distance it covers, and what its warhead does on the way
#[derive(Clone, Debug, PartialEq)]
pub struct Missile {
    pub vel: f64,
    pub range: f64,
    pub cloud: f64,
    pub aoe_vel: f64,
    pub drf: f64,
    pub delay: f64,
    pub mass: f64,
    pub agi: f64,
    /// only friend-or-foe missiles carry maxFOFTargetRange
    pub fof: Option<f64>,
}

pub struct MissileRange {
    pub lower: f64,
    pub higher: f64,
    pub chance: f64,
}

/// pyfa missileMaxRangeData (module.py:327-371): flight time T = delay + R/v; the range is full up to the reach of floor(T) seconds and
/// a `chance` fraction up to that of ceil(T). Friend-or-foe missiles are clamped to maxFOFTargetRange before the ship radius is subtracted
pub fn missile_range(m: &Missile, ship_r: f64) -> MissileRange {
    let t = fu(m.delay + if m.vel > 0.0 { ship_r / m.vel } else { 0.0 });
    let acc = |t: f64| t.min((m.mass * m.agi) / 1e6);
    let reach = |t: f64| (m.vel / 2.0) * acc(t) + m.vel * (t - acc(t));
    let (lo, hi) = (t.floor(), t.ceil());
    let (mut l, mut h) = (reach(lo), reach(hi));
    if let Some(fof) = m.fof.filter(|f| *f > 0.0) {
        l = l.min(fof);
        h = h.min(fof);
    }
    MissileRange { lower: (l - ship_r).max(0.0), higher: (h - ship_r).max(0.0), chance: t - lo }
}

/// the expectation of the two-step range
pub fn missile_mean_range(m: &Missile, ship_r: f64) -> f64 {
    let r = missile_range(m, ship_r);
    r.lower * (1.0 - r.chance) + r.higher * r.chance
}

/// pyfa _calcAggregatedDrf: fighters give factor and sensitivity separately
pub fn aggregated_drf(factor: f64, sensitivity: f64) -> f64 {
    let d = sensitivity.ln();
    if d == 0.0 || !d.is_finite() { 1.0 } else { factor.ln() / d }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// pyfa's floatUnerr keeps seven significant digits; the values are python's `round(v, 7 - ceil(log10(abs(v))))`
    #[test]
    fn float_cleaning_keeps_seven_significant_digits() {
        for (v, want) in [
            (123456.789, 123456.8),
            (0.12345678, 0.1234568),
            (1234567890.0, 1234568000.0),
            (-0.000123456789, -0.0001234568),
            (1234567.891, 1234568.0),
            (98765.43219, 98765.43),
            (5.0, 5.0),
            (0.5, 0.5),
        ] {
            assert_eq!(fu(v), want, "fu({v})");
        }
        assert_eq!(fu(0.0), 0.0);
        assert!(fu(f64::NAN).is_nan());
        assert_eq!(fu(f64::INFINITY), f64::INFINITY);
    }

    /// pyfa _calcAggregatedDrf: ln(factor) / ln(sensitivity), and 1 when the sensitivity says nothing (1, 0, or not a number)
    #[test]
    fn the_aggregated_reduction_is_a_ratio_of_logs() {
        assert_eq!(aggregated_drf(0.5, std::f64::consts::E), 0.5f64.ln());
        assert_eq!(aggregated_drf(0.5, 1.0), 1.0);
        assert_eq!(aggregated_drf(0.5, 0.0), 1.0);
        assert_eq!(aggregated_drf(0.5, f64::NAN), 1.0);
        assert_eq!(aggregated_drf(0.5, f64::INFINITY), 1.0);
    }

    fn missile(delay: f64, vel: f64, mass: f64, agi: f64, fof: Option<f64>) -> Missile {
        Missile { vel, range: 0.0, cloud: 0.0, aoe_vel: 0.0, drf: 1.0, delay, mass, agi, fof }
    }

    /// pyfa missileMaxRangeData: the flight time grows with the target's radius, and the range is the two-step expectation of eve's own
    /// function; the values are eve's (the analysis never sets a target, so the pictures and the oracle only ever see a radius of 0)
    #[test]
    fn a_missile_reaches_as_far_as_its_flight_time_and_the_target_allow() {
        let near = |a: f64, b: f64| assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} vs {b}");
        let m = missile(2.5, 4000.0, 1000.0, 3000.0, None);
        for (r, lower, higher, chance, mean) in [
            (0.0, 4000.0, 6000.0, 0.5, 5000.0),
            (350.0, 3650.0, 5650.0, 0.5874999999999999, 4825.0),
            (4200.0, 1800.0, 5800.0, 0.5499999999999998, 3999.9999999999995),
        ] {
            let got = missile_range(&m, r);
            near(got.lower, lower);
            near(got.higher, higher);
            near(got.chance, chance);
            near(missile_mean_range(&m, r), mean);
        }
        let fof = missile(7.0, 1500.0, 2000.0, 5000.0, Some(50000.0));
        for (r, lower, higher, chance, mean) in [
            (0.0, 5250.0, 5250.0, 0.0, 5250.0),
            (350.0, 4900.0, 5650.0, 0.233333, 5074.99975),
            (4200.0, 2550.0, 3300.0, 0.8000000000000007, 3150.0000000000005),
        ] {
            let got = missile_range(&fof, r);
            near(got.lower, lower);
            near(got.higher, higher);
            near(got.chance, chance);
            near(missile_mean_range(&fof, r), mean);
        }
        let still = missile(5.0, 0.0, 10.0, 5.0, None);
        assert_eq!(missile_mean_range(&still, 4200.0), 0.0);
    }
}
