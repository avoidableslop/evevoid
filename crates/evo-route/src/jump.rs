//! The chain of cyno jumps a capital makes (`planJump` of eve's `jump.ts`): the range its skills give, the isotopes each jump burns, the
//! cooldown before the next jump and the fatigue the jumps build.
//!
//! The formulas, as eve states them (checked there against the game's support article on jump fatigue):
//!
//! ```text
//! range         base × (1 + 0.2 × Jump Drive Calibration level)       level V doubles it
//! isotopes/LY   base × (1 − 0.1 × Jump Fuel Conservation level)       level V halves it
//! cooldown      max(1 + LY, fatigue before × 0.1) minutes, at most 30
//! new fatigue   max(10 × (1 + LY), fatigue before × (1 + LY)), at most 300 minutes
//! ```

use crate::{Band, Galaxy, Sys, band, js};

/// what a class of hull jumps and burns: the base range in light-years (before the skill), the isotopes it burns for each light-year
/// at Jump Fuel Conservation 0, and the multiplier a hull's own bonus makes of that (the jump freighters' skill halves it at level V)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull {
    pub id: &'static str,
    pub name: &'static str,
    pub base_ly: f64,
    pub iso_per_ly: f64,
    pub fuel_mult: f64,
}

/// the five classes, with the ranges level V of the skill makes of them (6, 7, 7.5, 8 and 10 light-years)
pub const HULLS: [Hull; 5] = [
    Hull { id: "super", name: "supercarrier / titan", base_ly: 3.0, iso_per_ly: 3000.0, fuel_mult: 1.0 },
    Hull { id: "cap", name: "dread / carrier / fax", base_ly: 3.5, iso_per_ly: 3000.0, fuel_mult: 1.0 },
    Hull { id: "cc", name: "command carrier", base_ly: 3.75, iso_per_ly: 3000.0, fuel_mult: 1.0 },
    Hull { id: "bops", name: "black ops", base_ly: 4.0, iso_per_ly: 700.0, fuel_mult: 1.0 },
    Hull { id: "jf", name: "rorqual / jump freighter", base_ly: 5.0, iso_per_ly: 9100.0, fuel_mult: 0.5 },
];

/// what a plan is asked, besides the two ends and the base range. A skill level, a fuel figure or a multiplier left `None` is the
/// default of eve's page (V, V, 3000 isotopes, 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opts {
    pub jdc: Option<f64>,
    pub jfc: Option<f64>,
    pub iso_per_ly: Option<f64>,
    /// keep the stops out of high security, where a jump drive cannot start
    pub avoid_hs: bool,
    pub fuel_mult: Option<f64>,
    /// false: the next jump is made the moment the last one's cooldown is over, so fatigue is not worn off by waiting (eve's default is true)
    pub wait_out_cooldown: bool,
    /// whether the map's regions are known, which is what bars the wormhole regions and Pochven; without them only the names do
    pub regions: bool,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { jdc: None, jfc: None, iso_per_ly: None, avoid_hs: false, fuel_mult: None, wait_out_cooldown: true, regions: false }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct JumpLeg {
    /// the places in the galaxy's list
    pub from: usize,
    pub to: usize,
    pub ly: f64,
    pub isotopes: f64,
    pub cooldown_min: f64,
    pub fatigue_after_min: f64,
    pub from_sec: f64,
    pub to_sec: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub found: bool,
    pub reason: Option<String>,
    pub legs: Vec<JumpLeg>,
    pub total_ly: f64,
    pub total_isotopes: f64,
    pub total_cooldown_min: f64,
    pub final_fatigue_min: f64,
    pub range_ly: f64,
    pub warnings: Vec<String>,
}

/// `distLy`: the straight distance between two systems, in light-years
pub fn dist_ly(a: &Sys, b: &Sys) -> f64 {
    js::hypot3(a.x - b.x, a.y - b.y, a.z - b.z)
}

/// systems named in the wormhole way that the J-number rule misses
const NAMED_WH: [&str; 6] = ["THERA", "SENTINEL MZ", "LIBERATED BARBICAN", "SANCTIFIED VIDETTE", "CONFLUX EYRIE", "AZDAJA REDOUBT"];

fn digits(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_digit())
}

/// a name that can only be a system a cyno cannot be lit in: J and six digits, J and four digits and a dash and more digits (J1226-0),
/// AD and three digits (the abyssal pockets), or one of the named wormhole hubs. Not J and anything: nullsec has J7-BDX and J2-PZ6.
fn unreachable_name(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix('J') {
        if digits(rest, 6) {
            return true;
        }
        if let Some((four, more)) = rest.split_once('-')
            && digits(four, 4)
            && !more.is_empty()
            && more.bytes().all(|b| b.is_ascii_digit())
        {
            return true;
        }
    }
    if let Some(rest) = name.strip_prefix("AD")
        && digits(rest, 3)
    {
        return true;
    }
    NAMED_WH.contains(&js::upper(name).as_str())
}

/// Pochven, and the wormhole, abyssal and virtual regions: no cyno is lit there
fn barred_region(region: u32) -> bool {
    region == 10000070 || region >= 11000001
}

impl Galaxy {
    /// The chain from one system to another: each jump goes to the system in range that leaves the least distance, which has to be nearer
    /// than where it started. `from` and `to` are what was typed (see [`Galaxy::resolve`]). Fatigue wears off while a cooldown is waited
    /// out unless the options say the jumps are made back to back.
    pub fn plan_jump(&self, from_q: &str, to_q: &str, base_range_ly: f64, opts: Opts) -> Plan {
        let jdc = js::min(5.0, js::max(0.0, opts.jdc.unwrap_or(5.0)));
        let jfc = js::min(5.0, js::max(0.0, opts.jfc.unwrap_or(5.0)));
        let iso_per_ly = opts.iso_per_ly.unwrap_or(3000.0);
        let fuel_mult = opts.fuel_mult.unwrap_or(1.0);
        let range_ly = base_range_ly * (1.0 + 0.2 * jdc);

        let empty = |reason: &str, warnings: Vec<String>| Plan {
            found: false,
            reason: Some(reason.to_string()),
            legs: Vec::new(),
            total_ly: 0.0,
            total_isotopes: 0.0,
            total_cooldown_min: 0.0,
            final_fatigue_min: 0.0,
            range_ly,
            warnings,
        };
        // not a number, or none: `direct > range` would be false for ever, and one jump of any length would be found, with no fuel
        if !range_ly.is_finite() || range_ly <= 0.0 {
            return empty("invalid jump range", Vec::new());
        }
        let barred = |s: &Sys| unreachable_name(&s.name) || (opts.regions && barred_region(s.region));

        let (Some(a), Some(b)) = (self.resolve(from_q), self.resolve(to_q)) else {
            return empty("check system names", Vec::new());
        };
        if self.systems[a].id == self.systems[b].id {
            return empty("check system names", Vec::new());
        }

        let mut warnings: Vec<String> = Vec::new();
        let (from, to) = (&self.systems[a], &self.systems[b]);
        if barred(from) || barred(to) {
            warnings.push("endpoint is in wormhole / abyssal / pochven space — cynos can't be lit there".to_string());
        }
        if opts.avoid_hs && (band(from.sec) == Band::High || band(to.sec) == Band::High) {
            warnings.push("endpoint is highsec — jump drives can't activate there or land on a cyno".to_string());
        }

        let pool: Vec<usize> = (0..self.systems.len())
            .filter(|&i| {
                let s = &self.systems[i];
                !barred(s) && (!opts.avoid_hs || (band(s.sec) != Band::High && s.sec > -1.05))
            })
            .collect();
        let mut legs: Vec<JumpLeg> = Vec::new();
        let (mut cur, mut fatigue, mut guard, mut prev_cd) = (a, 0.0_f64, 0, 0.0_f64);
        let (mut total_ly, mut total_iso, mut total_cd) = (0.0_f64, 0.0_f64, 0.0_f64);

        while self.systems[cur].id != self.systems[b].id {
            guard += 1;
            if guard > 60 {
                break;
            }
            let direct = dist_ly(&self.systems[cur], to);
            let (mut next, mut ly) = (b, direct);
            if direct > range_ly {
                // the system in range that leaves the least distance
                let mut best: Option<usize> = None;
                let mut best_left = f64::INFINITY;
                for &i in &pool {
                    if self.systems[i].id == self.systems[cur].id {
                        continue;
                    }
                    let hop = dist_ly(&self.systems[cur], &self.systems[i]);
                    if hop > range_ly {
                        continue;
                    }
                    let left = dist_ly(&self.systems[i], to);
                    if left < best_left {
                        best = Some(i);
                        best_left = left;
                    }
                }
                // it has to get strictly nearer, or two systems would bounce the jump between them until the count ran out
                let Some(best) = best.filter(|_| best_left < direct) else {
                    return Plan {
                        found: false,
                        reason: Some(format!("no midpoint within {} LY of {}", evo_core::format::to_fixed(range_ly, 1), self.systems[cur].name)),
                        legs,
                        total_ly,
                        total_isotopes: total_iso,
                        total_cooldown_min: total_cd,
                        final_fatigue_min: fatigue,
                        range_ly,
                        warnings,
                    };
                };
                next = best;
                ly = dist_ly(&self.systems[cur], &self.systems[best]);
            }
            // fatigue wears off in real time while the last jump's cooldown is waited out
            if opts.wait_out_cooldown {
                fatigue = js::max(0.0, fatigue - prev_cd);
            }
            let isotopes = js::round(ly * iso_per_ly * fuel_mult * (1.0 - 0.1 * jfc));
            let cooldown = js::min(30.0, js::max(1.0 + ly, fatigue * 0.1));
            fatigue = js::min(300.0, js::max(10.0 * (1.0 + ly), fatigue * (1.0 + ly)));
            legs.push(JumpLeg {
                from: cur,
                to: next,
                ly,
                isotopes,
                cooldown_min: cooldown,
                fatigue_after_min: fatigue,
                from_sec: self.systems[cur].sec,
                to_sec: self.systems[next].sec,
            });
            total_ly += ly;
            total_iso += isotopes;
            total_cd += cooldown;
            prev_cd = cooldown;
            cur = next;
        }

        if self.systems[cur].id != self.systems[b].id {
            return empty("hop limit exceeded — route too long", warnings);
        }
        Plan {
            found: true,
            reason: None,
            legs,
            total_ly,
            total_isotopes: total_iso,
            total_cooldown_min: total_cd,
            final_fatigue_min: fatigue,
            range_ly,
            warnings,
        }
    }
}
