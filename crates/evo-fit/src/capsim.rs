//! The capacitor simulation. Regeneration follows CCP's curve dC/dt = 10 Cmax / T (sqrt(C/Cmax) - C/Cmax) (peak 2.5 Cmax / T at 25 %);
//! modules draw at the start of a cycle and stall when the capacitor cannot cover them, as the client does.

use std::collections::HashMap;

/// `clip` and `reload`: after `clip` activations the module reloads for `reload` s (cap boosters, ancillary repairers); `offset`
/// staggers identical modules
#[derive(Clone, Debug)]
pub struct CapDraw {
    pub dur: f64,
    pub cap: f64,
    pub offset: f64,
    pub clip: f64,
    pub reload: f64,
    pub weapon: bool,
}

/// identical modules that are not weapons are staggered evenly across their cycle, as a pilot would start them (and as pyfa assumes): the
/// k-th of N gets an offset of k dur / N. Weapons fire together
pub fn stagger(ds: &[CapDraw]) -> Vec<CapDraw> {
    // a key that sees 0 and -0 as one, as the text JavaScript makes of a number does
    let key = |d: &CapDraw| {
        let z = |x: f64| if x == 0.0 { 0.0f64 } else { x };
        (z(d.dur).to_bits(), z(d.cap).to_bits())
    };
    let mut groups: HashMap<(u64, u64), usize> = HashMap::new();
    for d in ds.iter().filter(|d| !d.weapon) {
        *groups.entry(key(d)).or_default() += 1;
    }
    let mut seen: HashMap<(u64, u64), usize> = HashMap::new();
    ds.iter()
        .map(|d| {
            if d.weapon {
                return d.clone();
            }
            let k = key(d);
            let n = groups[&k];
            let i = *seen.get(&k).unwrap_or(&0);
            seen.insert(k, i + 1);
            if n > 1 { CapDraw { offset: d.offset + (i as f64 * d.dur) / n as f64, ..d.clone() } } else { d.clone() }
        })
        .collect()
}

struct CapState {
    c: f64,
    max: f64,
    t: f64,
}

impl CapState {
    fn rate(&self, c: f64) -> f64 {
        if self.max <= 0.0 || self.t <= 0.0 {
            return 0.0;
        }
        // at exactly 0 the square-root term is 0 too and the capacitor would never recover
        let x = (c / self.max).clamp(1e-6, 1.0);
        ((10.0 * self.max) / self.t) * (x.sqrt() - x)
    }
    /// midpoint integration, stable for the step sizes used (up to 0.5 s)
    fn tick(&mut self, dt: f64) {
        let k1 = self.rate(self.c);
        let k2 = self.rate(self.c + (k1 * dt) / 2.0);
        self.c = (self.c + k2 * dt).max(0.0).min(self.max);
    }
    /// take `n` GJ (negative injects); false when it cannot be afforded
    fn draw(&mut self, n: f64) -> bool {
        if n > 0.0 && self.c < n {
            return false;
        }
        self.c = self.max.min(self.c - n);
        true
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CapResult {
    pub stable: bool,
    /// the mean charge over the last quarter when stable, else the charge at the failure
    pub pct: f64,
    /// seconds until the first stalled cycle (none within the horizon: never)
    pub lasts: Option<f64>,
    /// seconds until the charge first reaches 0
    pub empty_at: Option<f64>,
    pub min_pct: f64,
}

pub fn sim_cap(max: f64, t_rech: f64, draws: &[CapDraw], horizon: f64) -> CapResult {
    let dt = 0.25;
    let mut st = CapState { c: max, max, t: t_rech };
    let mut next: Vec<f64> = draws.iter().map(|d| d.offset).collect();
    let mut used = vec![0u64; draws.len()];
    let (mut lasts, mut empty_at): (Option<f64>, Option<f64>) = (None, None);
    let (mut min_c, mut tail, mut tail_n) = (st.c, 0.0, 0u64);
    let tail_from = horizon * 0.75;
    let mut t = 0.0;
    while t < horizon {
        for (k, d) in draws.iter().enumerate() {
            if t + 1e-9 < next[k] {
                continue;
            }
            if st.draw(d.cap) {
                used[k] += 1;
                let reloading = d.clip > 0.0 && (used[k] as f64) % d.clip == 0.0;
                next[k] += d.dur + if reloading { d.reload } else { 0.0 };
            } else if lasts.is_none() {
                lasts = Some(t);
            }
        }
        if empty_at.is_none() && st.c <= 1e-9 {
            empty_at = Some(t);
        }
        st.tick(dt);
        if st.c < min_c {
            min_c = st.c;
        }
        if t >= tail_from {
            tail += st.c;
            tail_n += 1;
        }
        // a stalled fit is done once we have charted a while past the stall
        if let Some(l) = lasts
            && t > l + 60.0
            && t > 120.0
        {
            break;
        }
        t += dt;
    }
    let stable = lasts.is_none();
    let pct = if stable {
        if tail_n > 0 && max > 0.0 { (tail / tail_n as f64 / max) * 100.0 } else { 0.0 }
    } else if max > 0.0 {
        (st.c / max) * 100.0
    } else {
        0.0
    };
    CapResult { stable, pct, lasts, empty_at, min_pct: if max > 0.0 { (min_c / max) * 100.0 } else { 0.0 } }
}
