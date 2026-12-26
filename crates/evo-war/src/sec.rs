//! How the game shows a system's security, as `src/lib/format.ts` does (`secDisp`, `secStr`, `secBand`, `secColor`): the true security
//! rounded to one decimal, half away from zero, except that a system above nothing is never shown as 0.0.

use crate::js_round;

/// the security a system is shown with. A true security under 0.05 and above zero shows as 0.1 (so lowsec never reads as 0.0), the rest
/// rounds to one decimal away from zero (0.45 to 0.49 shows as 0.5, and is high security), and a negative one keeps its sign. Anything
/// that is not a number is 0.
pub fn sec_disp(s: f64) -> f64 {
    if !s.is_finite() {
        return 0.0;
    }
    if s > 0.0 && s < 0.05 {
        return 0.1;
    }
    let r = s.signum() * js_round(s.abs() * 10.0) / 10.0;
    if r == 0.0 { 0.0 } else { r }
}

/// the security as printed: one decimal
pub fn sec_str(s: f64) -> String {
    format!("{:.1}", sec_disp(s))
}

/// the three classes of space
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    High,
    Low,
    Null,
}

impl Band {
    /// the short name the web prints
    pub fn short(self) -> &'static str {
        match self {
            Band::High => "hs",
            Band::Low => "ls",
            Band::Null => "ns",
        }
    }
}

/// high from 0.45 up (it shows as 0.5), low above zero, null at zero and under
pub fn sec_band(s: f64) -> Band {
    if s >= 0.45 {
        Band::High
    } else if s > 0.0 {
        Band::Low
    } else {
        Band::Null
    }
}

/// the colour of the in-game security ramp, as 0xRRGGBB, keyed on the shown value
pub fn sec_color(s: f64) -> u32 {
    let t = sec_disp(s);
    const RAMP: [(f64, u32); 10] = [
        (1.0, 0xb2e8b2),
        (0.9, 0x8fd18f),
        (0.8, 0x74c474),
        (0.7, 0x66bb60),
        (0.6, 0x60b86a),
        (0.5, 0x78b544),
        (0.4, 0xc8a62a),
        (0.3, 0xd98a28),
        (0.2, 0xe06a24),
        (0.1, 0xd94f2c),
    ];
    RAMP.iter().find(|(at, _)| t >= *at).map_or(0xc22626, |(_, c)| *c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_above_nothing_never_shows_as_zero_and_a_negative_one_keeps_its_sign() {
        assert_eq!(sec_disp(0.01), 0.1);
        assert_eq!(sec_disp(0.049), 0.1);
        assert_eq!(sec_disp(0.05), 0.1);
        assert_eq!(sec_disp(0.0), 0.0);
        assert_eq!(sec_str(0.0), "0.0");
        assert_eq!(sec_str(-0.04), "0.0", "it is not shown as minus zero");
        assert_eq!(sec_str(-0.3), "-0.3");
        assert_eq!(sec_str(-0.95), "-1.0");
        assert_eq!(sec_str(0.45), "0.5");
        assert_eq!(sec_str(0.4499), "0.4");
        assert_eq!(sec_str(0.9459), "0.9");
        assert_eq!(sec_str(f64::NAN), "0.0");
        assert_eq!(sec_str(f64::INFINITY), "0.0");
    }

    #[test]
    fn the_bands_split_at_the_true_security_and_not_the_shown_one() {
        assert_eq!(sec_band(0.45), Band::High);
        assert_eq!(sec_band(0.449), Band::Low);
        assert_eq!(sec_band(0.01), Band::Low);
        assert_eq!(sec_band(0.0), Band::Null);
        assert_eq!(sec_band(-0.4), Band::Null);
        assert_eq!([Band::High, Band::Low, Band::Null].map(Band::short), ["hs", "ls", "ns"]);
    }

    #[test]
    fn the_ramp_is_keyed_on_the_shown_value() {
        assert_eq!(sec_color(1.0), 0xb2e8b2);
        assert_eq!(sec_color(0.46), 0x78b544, "0.46 shows as 0.5 and takes its green");
        assert_eq!(sec_color(0.44), 0xc8a62a);
        assert_eq!(sec_color(0.04), 0xd94f2c, "shows as 0.1");
        assert_eq!(sec_color(0.0), 0xc22626);
        assert_eq!(sec_color(-0.9), 0xc22626);
    }
}
