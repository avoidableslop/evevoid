//! The Reactive Armor Hardener, a port of pyfa's `adaptiveArmorHardener` effect (eos/effects.py Effect4928, v2.69.2).
//!
//! The hardener is not a static one: every cycle it moves `resistanceShiftAmount` percentage points of resistance from the two armor
//! damage types that took the least damage onto the two that took the most, so against a fixed damage pattern it settles on a fixed point
//! or a short limit cycle. pyfa runs up to 50 cycles, finds the first repeated profile (tolerance 1e-6), averages the profiles in the loop
//! (the last 20 when none was found) and rounds each resonance to 3 decimals (python's `round`: half to even on the exact binary value).
//! That averaged resonance is then multiplied into the ship's armor resonance with stacking penalties in the penalty group 'preMul', the
//! group damage controls use (and not the one plain armor hardeners use): in the evaluator, the operation-0 chain.

use crate::dogma::{Calc, ItemId, Kind, attr, stack};
use crate::stats::{Dmg, Resists};

/// em, thermal, kinetic, explosive: the order of a damage profile and of pyfa's tuples
pub type Res4 = [f64; 4];

/// python's round(x, 3): correctly rounded on the exact binary value, an exact tie (only k/16 with k odd lands on one at three places) to
/// the even digit. Rust's own formatting does exactly that, so it is used as it is.
pub fn py_round3(x: f64) -> f64 {
    format!("{x:.3}").parse().unwrap_or(x)
}

pub struct RahResult {
    /// the adapted resonance (3 places)
    pub res: Res4,
    /// the cycles simulated before the loop was found (or 50)
    pub cycles: usize,
    /// where in the list of cycles the loop starts, none when no loop was found
    pub loop_start: Option<usize>,
}

/// eos/effects.py:16397-16475. `ship_res` is the ship's armor resonance at the time the hardener is applied (everything but this one
/// folded in), `amounts` the damage pattern (any scale), `shift_pct` resistanceShiftAmount (percent) and `mod_res` the module's own
/// resonance attributes.
pub fn rah_shift(ship_res: Res4, amounts: Res4, shift_pct: f64, mod_res: Res4) -> RahResult {
    let base: Vec<f64> = (0..4).map(|i| amounts[i] * ship_res[i]).collect();
    let shift = shift_pct / 100.0;
    let mut r: Vec<f64> = mod_res.to_vec();
    let mut cycle_list: Vec<[f64; 4]> = vec![];
    let mut loop_start: Option<usize> = None;
    for _ in 0..50 {
        // pyfa's order (em, expl, kin, therm) emulates the in-game tie break
        let mut s: Vec<(usize, f64, f64)> = [0usize, 3, 2, 1].iter().map(|&i| (i, base[i] * r[i], r[i])).collect();
        s.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)); // stable, like python's sorted
        let (c0, c1, c2, c3);
        if s[2].1 == 0.0 {
            c0 = 1.0 - s[0].2;
            c1 = 1.0 - s[1].2;
            c2 = 1.0 - s[2].2;
            c3 = -(c0 + c1 + c2);
        } else if s[1].1 == 0.0 {
            c0 = 1.0 - s[0].2;
            c1 = 1.0 - s[1].2;
            c2 = -(c0 + c1) / 2.0;
            c3 = -(c0 + c1) / 2.0;
        } else {
            c0 = shift.min(1.0 - s[0].2);
            c1 = shift.min(1.0 - s[1].2);
            c2 = -(c0 + c1) / 2.0;
            c3 = -(c0 + c1) / 2.0;
        }
        r[s[0].0] = s[0].2 + c0;
        r[s[1].0] = s[1].2 + c1;
        r[s[2].0] = s[2].2 + c2;
        r[s[3].0] = s[3].2 + c3;
        for (i, v) in cycle_list.iter().enumerate() {
            if (r[0] - v[0]).abs() <= 1e-6 && (r[1] - v[1]).abs() <= 1e-6 && (r[2] - v[2]).abs() <= 1e-6 && (r[3] - v[3]).abs() <= 1e-6 {
                loop_start = Some(i);
                break;
            }
        }
        if loop_start.is_some() {
            break;
        }
        cycle_list.push([r[0], r[1], r[2], r[3]]);
    }
    // no loop: the last 20, as python's negative slice
    let from = loop_start.unwrap_or_else(|| cycle_list.len().saturating_sub(20));
    let looped = &cycle_list[from..];
    let mut res = [0.0; 4];
    for (k, out) in res.iter_mut().enumerate() {
        *out = py_round3(looped.iter().fold(0.0, |x, c| x + c[k]) / looped.len() as f64);
    }
    RahResult { res, cycles: cycle_list.len(), loop_start }
}

/// the armor attributes in the order of a damage profile: em, thermal, kinetic, explosive
const ARMOR_RES: [i32; 4] = [attr::AR_RES[0], attr::AR_RES[3], attr::AR_RES[2], attr::AR_RES[1]];
pub const RAH_EFFECT: &str = "adaptiveArmorHardener";

/// the operation-0 (preMul) multipliers on the ship's armor resonance that fitted modules bring (a damage control, bastion mode): the
/// chain the hardener joins. The state gate is the evaluator's: passive always, online from 1, active from 2, overheated from 3.
fn pre_mul_chain(c: &Calc, attr: i32) -> Vec<f64> {
    let mut out = vec![];
    for (id, it) in c.items.iter().enumerate() {
        if matches!(it.kind, Kind::Char | Kind::Skill) {
            continue;
        }
        for eid in &it.effects {
            let Some(e) = c.db.effect(*eid) else { continue };
            if e.7.is_empty() {
                continue;
            }
            let live = match e.1 {
                0 => true,
                4 => it.state >= 1,
                1 => it.state >= 2,
                5 => it.state >= 3,
                _ => false,
            };
            if !live {
                continue; // a charge never stack-penalises (below), so its own state needs no check here
            }
            for [dom, func, modified, modifying, op, _] in e.7.iter().copied() {
                if dom != 0 || func != 0 || op != 0 || modified != attr as i64 {
                    continue;
                }
                // bonuses of these never stack-penalise
                if matches!(it.kind, Kind::Ship | Kind::Implant | Kind::Sub | Kind::Charge | Kind::Mode) {
                    continue;
                }
                if !it.base.contains_key(&(modifying as i32)) {
                    continue;
                }
                out.push(c.get(id, modifying as i32));
            }
        }
    }
    out
}

/// the active hardeners in fit order
pub fn rah_modules(c: &Calc) -> Vec<ItemId> {
    c.modules.iter().copied().filter(|m| c.items[*m].kind == Kind::Module && c.items[*m].state >= 2 && c.has_effect(*m, RAH_EFFECT)).collect()
}

/// the ship's armor resonance with every active hardener applied, in module order (pyfa applies them one after the other: the second sees
/// the first's result), against a damage profile
pub fn armor_with_rahs(c: &Calc, pattern: &Dmg) -> Resists {
    let dcu: Vec<Vec<f64>> = ARMOR_RES.iter().map(|a| pre_mul_chain(c, *a)).collect();
    let mut chains = dcu.clone();
    let pre: Vec<f64> = ARMOR_RES.iter().map(|a| c.get(c.ship, *a)).collect(); // the ship's value, hardeners not included
    let ship_now = |chains: &[Vec<f64>]| -> Res4 {
        let mut r = [0.0; 4];
        for (i, out) in r.iter_mut().enumerate() {
            *out = (pre[i] / stack(&dcu[i])) * stack(&chains[i]);
        }
        r
    };
    for m in rah_modules(c) {
        let mod_res: Res4 = [c.get(m, ARMOR_RES[0]), c.get(m, ARMOR_RES[1]), c.get(m, ARMOR_RES[2]), c.get(m, ARMOR_RES[3])];
        let sim = rah_shift(ship_now(&chains), *pattern, c.get(m, 1849), mod_res);
        for i in 0..4 {
            chains[i].push(sim.res[i]);
        }
    }
    let f = ship_now(&chains);
    Resists { em: f[0], therm: f[1], kin: f[2], expl: f[3] }
}

#[cfg(test)]
mod tests {
    use super::py_round3;

    /// python's `round(x, 3)`, which the game's own hardener simulation uses: an exact tie goes to the even last digit, anything else to the
    /// nearest. The values below are what python prints for them.
    #[test]
    fn rounding_is_pythons_not_javascripts() {
        for (x, want) in
            [(0.0625, 0.062), (0.1875, 0.188), (0.3125, 0.312), (0.4375, 0.438), (0.5625, 0.562), (0.6875, 0.688), (0.8125, 0.812), (0.9375, 0.938)]
        {
            assert_eq!(py_round3(x), want, "round({x}, 3)");
        }
        assert_eq!(py_round3(0.5), 0.5);
        assert_eq!(py_round3(0.1234), 0.123);
        assert_eq!(py_round3(0.1236), 0.124);
        assert_eq!(py_round3(0.0), 0.0);
        assert_eq!(py_round3(1.0), 1.0);
        assert_eq!(py_round3(2.0625), 2.062);
    }
}
