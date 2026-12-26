//! Fit assembly: a fit pasted in EFT, the default state of a module, and the analysis of a fit (the figures of `stats`, the capacitor
//! run, and the handful of headline numbers). eve's `src/lib/fit/fit.ts`.

use crate::capsim::{CapDraw, CapResult, sim_cap, stagger};
use crate::data::{FitDb, Slot};
use crate::dogma::{Calc, DroneIn, FitInput, ModuleIn};
use crate::stats::{Dmg, Stats, UNIFORM, ehp_divider, stats_of};
use evo_intel::js;

const ONLINE_ONLY: [&str; 4] = ["moduleBonusAssaultDamageControl", "moduleBonusIndustrialInvulnerability", "microJumpDrive", "microJumpPortalDrive"];

/// the state a module starts in: one that has an activation effect is active, the rest are online
pub fn default_state(db: &FitDb, type_id: u32) -> u8 {
    let Some(t) = db.type_(type_id) else { return 1 };
    if matches!(db.slot_of(type_id), Some(Slot::Rig | Slot::Sub)) {
        return 1;
    }
    // modules players run online (a cycling damage control or jump drive is the wrong default)
    if t.8.iter().any(|e| db.effect(*e).is_some_and(|e| ONLINE_ONLY.contains(&e.0.as_str()))) {
        return 1;
    }
    for e in &t.8 {
        if let Some(ef) = db.effect(*e)
            && (ef.1 == 1 || ef.1 == 2)
            && ef.2 != 0
        {
            return 2;
        }
    }
    1
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedFit {
    pub input: FitInput,
    pub name: String,
    pub ship_name: String,
    /// the names the game's data does not know, and the charges that do not fit
    pub unknown: Vec<String>,
    /// (type, quantity): what sits in the cargo block
    pub cargo: Vec<(u32, f64)>,
}

/// the blank-line runs before the cargo block: low, mid, high and rig (the in-game and pyfa layouts both put a blank line between groups).
/// A module past them is spare stock listed in the cargo block, not fitted; a subsystem stays fitted
pub const RACK_RUNS: u32 = 4;

/// the group breaks a run of blank lines makes: the in-game copy puts one blank line between groups; eve's export and pyfa's put two
/// between the rack groups and the drone and cargo groups, so a double blank counts as two breaks
pub fn group_breaks(blanks: u32) -> u32 {
    if blanks >= 2 { 2 } else { blanks }
}

/// `^\[(.+?),\s*(.+?)\]\s*$`, with the choices JavaScript's engine makes: the first group as short as it can be, the white space after the
/// comma as long as it can be and then shorter, the second group as short as it can be
pub fn header(line: &str) -> Option<(String, String)> {
    let ch: Vec<char> = line.chars().collect();
    if ch.first() != Some(&'[') {
        return None;
    }
    let dot = |c: char| !js::is_terminator(c);
    let mut l = 1;
    while 1 + l < ch.len() {
        if !dot(ch[l]) {
            return None;
        }
        if ch[1 + l] == ',' {
            let after = 2 + l;
            let mut ws = 0;
            while after + ws < ch.len() && js::is_space(ch[after + ws]) {
                ws += 1;
            }
            for k in (0..=ws).rev() {
                let start = after + k;
                let mut m = 1;
                while start + m <= ch.len() {
                    if !dot(ch[start + m - 1]) {
                        break;
                    }
                    if start + m < ch.len() && ch[start + m] == ']' && ch[start + m + 1..].iter().all(|c| js::is_space(*c)) {
                        return Some((ch[1..1 + l].iter().collect(), ch[start..start + m].iter().collect()));
                    }
                    m += 1;
                }
            }
        }
        l += 1;
    }
    None
}

/// `/^\[(empty|.*slot)/i` and the line ends in `]`: a marker, not an item
fn is_marker(l: &str) -> bool {
    let Some(rest) = l.strip_prefix('[') else { return false };
    if !l.ends_with(']') {
        return false;
    }
    let lower = rest.to_ascii_lowercase();
    if lower.starts_with("empty") {
        return true;
    }
    let seg: String = lower.chars().take_while(|c| !js::is_terminator(*c)).collect();
    seg.contains("slot")
}

/// `/^\[empty\s+(\w+)\s+slot\]$/i`: the word between "empty" and "slot"
fn empty_slot_word(l: &str) -> Option<String> {
    let rest = l.strip_prefix('[')?;
    let rest = rest.get(..5).filter(|h| h.eq_ignore_ascii_case("empty")).map(|_| &rest[5..])?;
    let rest = rest.strip_suffix(']')?;
    let ch: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < ch.len() && js::is_space(ch[i]) {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    let ws_end = i;
    // the word, then white space, then "slot": \w+ is greedy but must leave room for \s+slot
    let tail: String = ch[ws_end..].iter().collect();
    let tl = tail.to_ascii_lowercase();
    let body = tl.strip_suffix("slot")?;
    let body_chars: Vec<char> = body.chars().collect();
    let mut e = body_chars.len();
    while e > 0 && js::is_space(body_chars[e - 1]) {
        e -= 1;
    }
    if e == body_chars.len() || e == 0 {
        return None;
    }
    let word: String = tail.chars().take(e).collect();
    if word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { Some(word) } else { None }
}

fn slot_word(w: &str) -> Option<Slot> {
    match w.to_ascii_lowercase().as_str() {
        "high" | "hi" => Some(Slot::High),
        "med" | "medium" | "mid" => Some(Slot::Mid),
        "low" => Some(Slot::Low),
        "rig" => Some(Slot::Rig),
        "subsystem" | "sub" => Some(Slot::Sub),
        _ => None,
    }
}

/// the offline marker at the end of a line (`/\s*\/\s*OFFLINE\s*$/i`): what is left of the line, when there is one
fn strip_offline(l: &str) -> Option<&str> {
    let t = l.trim_end_matches(js::is_space);
    let n = t.len().checked_sub(7).filter(|n| t.is_char_boundary(*n))?;
    if !t[n..].eq_ignore_ascii_case("offline") {
        return None;
    }
    let t = t[..n].trim_end_matches(js::is_space);
    let t = t.strip_suffix('/')?;
    Some(t.trim_end_matches(js::is_space))
}

/// `/^(.*\S)\s+x\s?([\d,]+)$/i`: the name and the quantity text
fn split_qty(body: &str) -> Option<(&str, String)> {
    let ch: Vec<(usize, char)> = body.char_indices().collect();
    let n = ch.len();
    let mut p = n;
    while p > 0 && (ch[p - 1].1.is_ascii_digit() || ch[p - 1].1 == ',') {
        p -= 1;
    }
    if p == n {
        return None;
    }
    let q = if p > 0 && js::is_space(ch[p - 1].1) { p - 1 } else { p };
    if q == 0 || !matches!(ch[q - 1].1, 'x' | 'X') {
        return None;
    }
    let xi = q - 1;
    let mut e = xi;
    while e > 0 && js::is_space(ch[e - 1].1) {
        e -= 1;
    }
    if e == xi || e == 0 || ch[..e].iter().any(|(_, c)| js::is_terminator(*c)) {
        return None;
    }
    let end = if e < n { ch[e].0 } else { body.len() };
    let qty: String = ch[p..].iter().map(|(_, c)| *c).filter(|c| *c != ',').collect();
    Some((&body[..end], qty))
}

pub fn parse_fit(db: &FitDb, text: &str) -> Option<ParsedFit> {
    let text = text.trim_start_matches(js::is_space);
    let lines = js::lines(text);
    let (ship_name, name) = header(lines[0])?;
    let ship = db.by_name(&ship_name).filter(|s| db.is_ship(*s))?;
    let mut out = ParsedFit { input: FitInput::new(ship), name, ship_name, unknown: vec![], cargo: vec![] };
    let mut drones: Vec<DroneIn> = vec![];
    // socket positions per rack: `[Empty Low slot]` stubs occupy a position (pyfa keeps placeholder modules)
    let mut next_pos: [u32; 5] = [0; 5];
    let idx = |s: Slot| match s {
        Slot::High => 0,
        Slot::Mid => 1,
        Slot::Low => 2,
        Slot::Rig => 3,
        Slot::Sub => 4,
    };
    let mut pos_of: Vec<u32> = vec![];
    let mut gaps = [false; 5];
    // the blank-line runs seen so far (a run counts once), and whether a line has been read yet
    let (mut runs, mut blanks, mut begun) = (0u32, 0u32, false);
    for raw in &lines[1..] {
        let l = js::trim(raw);
        if l.is_empty() {
            if begun {
                blanks += 1;
            }
            continue;
        }
        runs += group_breaks(blanks);
        blanks = 0;
        begun = true;
        if is_marker(l) {
            if let Some(sl) = empty_slot_word(l).and_then(|w| slot_word(&w)) {
                next_pos[idx(sl)] += 1;
                gaps[idx(sl)] = true;
            }
            continue;
        }
        let stripped = strip_offline(l);
        let offline = stripped.is_some();
        let body = stripped.unwrap_or(l);
        let (name_line, qty) = match split_qty(body) {
            Some((n, q)) => (n, 1f64.max(q.parse::<f64>().unwrap_or(1.0))),
            None => (body, 1.0),
        };
        let ci = name_line.find(',').filter(|i| *i > 0);
        let mod_name = js::trim(ci.map_or(name_line, |i| &name_line[..i])).to_string();
        let chg_name = ci.map_or("", |i| js::trim(&name_line[i + 1..])).to_string();
        let Some(id) = db.by_name(&mod_name) else {
            out.unknown.push(mod_name);
            continue;
        };
        let slot = db.slot_of(id);
        if let Some(sl) = slot
            && runs >= RACK_RUNS
            && sl != Slot::Sub
        {
            // a spare module, and a charge named on its line, are both cargo: neither is dropped
            out.cargo.push((id, qty));
            if !chg_name.is_empty() {
                match db.by_name(&chg_name) {
                    Some(c) => out.cargo.push((c, qty)),
                    None => out.unknown.push(chg_name),
                }
            }
            continue;
        }
        if let Some(sl) = slot {
            let mut m = ModuleIn { slot: sl, type_id: id, state: if offline { 0 } else { default_state(db, id) }, charge: None, pos: None, mutation: None };
            pos_of.push(next_pos[idx(sl)]);
            next_pos[idx(sl)] += 1;
            if !chg_name.is_empty() {
                let c = db.by_name(&chg_name);
                match c {
                    Some(c) if db.is_charge(c) => {
                        if db.charges_for(id).contains(&c) {
                            m.charge = Some(c);
                        } else {
                            out.unknown.push(format!("{chg_name} (does not fit {mod_name})"));
                        }
                    }
                    Some(_) => {}
                    None => out.unknown.push(chg_name),
                }
            }
            out.input.modules.push(m);
        } else if db.is_drone(id) {
            match drones.iter_mut().find(|d| d.type_id == id) {
                Some(d) => d.count += qty,
                None => drones.push(DroneIn { type_id: id, count: qty, active: true, squads: None }),
            }
        } else if db.is_implant(id) {
            out.input.implants.push(id);
        } else {
            out.cargo.push((id, qty));
        }
    }
    // only racks that really have gaps carry positions (a packed rack is the default)
    for (m, p) in out.input.modules.iter_mut().zip(pos_of) {
        if gaps[idx(m.slot)] {
            m.pos = Some(p);
        }
    }
    out.input.drones = drones;
    Some(out)
}

/// the headline figures
#[derive(Clone, Debug)]
pub struct Metrics {
    pub dps: f64,
    pub volley: f64,
    pub sustained: f64,
    pub ehp: f64,
    pub shield_ehp: f64,
    pub armor_ehp: f64,
    pub hull_ehp: f64,
    /// the repairs in effective hit points per second against the profile
    pub rep_ehps: f64,
    pub speed: f64,
    pub speed_prop: f64,
    pub align: f64,
    pub sig: f64,
    pub cpu: f64,
    pub cpu_max: f64,
    pub pg: f64,
    pub pg_max: f64,
    pub cap_stable: bool,
    pub cap_pct: f64,
    pub cap_lasts: Option<f64>,
    pub lock_range: f64,
    pub scan_res: f64,
}

pub struct Analysis<'a> {
    pub stats: Stats,
    pub cap: CapResult,
    pub m: Metrics,
    pub calc: Calc<'a>,
}

pub fn analyse<'a>(db: &'a FitDb, input: &FitInput, profile: &Dmg, horizon: f64) -> Analysis<'a> {
    let calc = Calc::new(db, input);
    let stats = stats_of(&calc, profile);
    let draws: Vec<CapDraw> = stats
        .cap
        .cycles
        .iter()
        .map(|c| CapDraw {
            dur: c.dur,
            cap: c.cap,
            offset: 0.0,
            clip: c.mag,
            reload: c.reload,
            weapon: stats.off.weapons.iter().any(|w| w.module == Some(c.module)),
        })
        .collect();
    let cap = sim_cap(stats.cap.capacity, stats.cap.recharge_t, &stagger(&draws), horizon);
    let tk = |l: &crate::stats::Layer| ehp_divider(&l.res, profile);
    let rep_ehps = stats.def.rep_shield / tk(&stats.def.shield) + stats.def.rep_armor / tk(&stats.def.armor) + stats.def.rep_hull / tk(&stats.def.hull);
    let m = Metrics {
        dps: stats.off.dps,
        volley: stats.off.volley,
        sustained: stats.off.sustained,
        ehp: stats.def.ehp,
        shield_ehp: stats.def.shield.ehp,
        armor_ehp: stats.def.armor.ehp,
        hull_ehp: stats.def.hull.ehp,
        rep_ehps,
        speed: stats.nav.speed,
        speed_prop: stats.nav.speed_prop,
        align: stats.nav.align,
        sig: stats.nav.sig,
        cpu: stats.res.cpu.0,
        cpu_max: stats.res.cpu.1,
        pg: stats.res.pg.0,
        pg_max: stats.res.pg.1,
        cap_stable: cap.stable,
        cap_pct: cap.pct,
        cap_lasts: cap.lasts,
        lock_range: stats.tgt.range,
        scan_res: stats.tgt.scan_res,
    };
    Analysis { stats, cap, m, calc }
}

/// the analysis the page shows: against an even damage profile, over two hours of capacitor
pub fn analyse_default<'a>(db: &'a FitDb, input: &FitInput) -> Analysis<'a> {
    analyse(db, input, &UNIFORM, 7200.0)
}
