//! The ship's figures on top of the evaluator: resources, defence (layers, resists, effective hit points, repairs), the capacitor's inputs,
//! navigation, targeting and the list of weapons. Every number is read from evaluated attributes; the only physics written out here are
//! the few formulas dogma itself does not encode (the boost of a propulsion module, the time to align, passive shield regeneration, the
//! time to lock). A port of eve's `src/lib/fit/stats.ts`.

use crate::damage::{Missile, aggregated_drf, fu, missile_mean_range, missile_range};
use crate::dogma::{Calc, Extra, ItemId, Kind, attr};
use crate::rah::{armor_with_rahs, rah_modules};

/// em, thermal, kinetic, explosive
pub type Dmg = [f64; 4];
pub const UNIFORM: Dmg = [0.25, 0.25, 0.25, 0.25];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resists {
    pub em: f64,
    pub therm: f64,
    pub kin: f64,
    pub expl: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub hp: f64,
    pub res: Resists,
    pub ehp: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayerKind {
    Shield,
    Armor,
    Hull,
}

/// a JavaScript `a || b`
fn or(x: f64, d: f64) -> f64 {
    if x == 0.0 || x.is_nan() { d } else { x }
}

#[derive(Clone, Debug)]
pub struct Cycle {
    pub module: ItemId,
    pub name: String,
    pub effect: String,
    /// s
    pub dur: f64,
    /// GJ per cycle (negative: a gain)
    pub cap: f64,
    /// hit points per cycle (local repair modules)
    pub rep: f64,
    pub layer: Option<LayerKind>,
    /// cycles before a reload (a magazine), and the reload time in s; 0 for none
    pub mag: f64,
    pub reload: f64,
    /// the average cycle time with reloads and the reactivation delay (the duration when there are none)
    pub avg: f64,
    /// moduleReactivationDelay, s
    pub delay: f64,
}

/// average seconds per cycle when a clip of `n` cycles is followed by a reload of `r` s (pyfa getCycleParameters): n-1 plain cycles then
/// one that ends in the reload, so dur + r / n. `f` is moduleReactivationDelay (s): idle time after every cycle; a reload no longer than
/// the delay happens inside it.
pub fn avg_cycle(dur: f64, n: f64, r: f64, f: f64) -> f64 {
    if n == 0.0 || n.is_nan() || r <= 0.0 || f >= r {
        return dur + f;
    }
    dur + (f * (n - 1.0) + r) / n
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeaponKind {
    Turret,
    Launcher,
    Drone,
    Smartbomb,
    Bomb,
    Vorton,
    GuidedBomb,
    Doomsday,
    Breacher,
    Fighter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dd {
    pub single: bool,
    pub titan: bool,
    pub sig: f64,
    pub range: f64,
    pub pulses: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Breacher {
    pub abs: f64,
    pub rel: f64,
    pub ticks: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FighterInfo {
    pub prefix: String,
    pub bomb: bool,
    pub speed: f64,
    pub radius: f64,
    pub opt: f64,
    pub fall: f64,
    pub er: f64,
    pub ev: f64,
    pub drf: f64,
    pub resist: Option<String>,
}

#[derive(Clone, Debug)]
pub struct WeaponStat {
    pub kind: WeaponKind,
    pub module: Option<ItemId>,
    pub drone: Option<ItemId>,
    pub type_id: u32,
    pub name: String,
    pub charge: String,
    pub count: f64,
    /// damage per shot per type (the multiplier included)
    pub shot: Dmg,
    pub cycle: f64,
    /// all `count` units, no reload
    pub dps: f64,
    /// with the reload
    pub sustained: f64,
    pub volley: f64,
    /// (step, max) of a spooling weapon
    pub spool: Option<(f64, f64)>,
    pub opt: f64,
    pub fall: f64,
    pub track: f64,
    pub opt_sig: f64,
    pub missile: Option<Missile>,
    /// the damage bypasses the target's resists (a breacher's damage over time)
    pub pure: bool,
    /// a bomb's explosion range
    pub blast: Option<f64>,
    pub dd: Option<Dd>,
    pub breacher: Option<Breacher>,
    pub fighter: Option<FighterInfo>,
    pub drone_speed: Option<f64>,
    pub radius: Option<f64>,
    pub cap_per_cycle: f64,
    pub active: bool,
}

/// used / total
pub type Use = (f64, f64);

#[derive(Clone, Debug)]
pub struct Fighters {
    pub tubes: Use,
    pub light: Use,
    pub support: Use,
    pub heavy: Use,
    pub bay: Use,
    pub squadrons: f64,
}

#[derive(Clone, Debug)]
pub struct Slots {
    pub high: Use,
    pub mid: Use,
    pub low: Use,
    pub rig: Use,
    pub sub: Use,
}

#[derive(Clone, Debug)]
pub struct Res {
    pub cpu: Use,
    pub pg: Use,
    pub cal: Use,
    pub bw: Use,
    pub bay: Use,
    pub slots: Slots,
    pub turrets: Use,
    pub launchers: Use,
    pub max_drones: f64,
    /// the drone control range, m (20 km and what skills, modules and the hull add)
    pub drone_range: f64,
    pub fighters: Fighters,
}

#[derive(Clone, Debug)]
pub struct Def {
    pub shield: Layer,
    pub armor: Layer,
    pub hull: Layer,
    pub ehp: f64,
    pub shield_regen_peak: f64,
    pub shield_regen_avg25: f64,
    /// hit points per second, raw, active modules
    pub rep_shield: f64,
    pub rep_armor: f64,
    pub rep_hull: f64,
    pub cap_per_sec_rep: f64,
}

#[derive(Clone, Debug)]
pub struct CapInputs {
    pub capacity: f64,
    pub recharge_t: f64,
    pub peak_regen: f64,
    pub use_: f64,
    pub cycles: Vec<Cycle>,
}

#[derive(Clone, Debug)]
pub struct Nav {
    pub speed: f64,
    pub speed_prop: f64,
    pub mass: f64,
    pub mass_prop: f64,
    pub align: f64,
    pub align_prop: f64,
    pub sig: f64,
    pub sig_prop: f64,
    pub warp: f64,
    pub prop: Option<String>,
    /// AU a full capacitor can warp; 0 when the hull has no warpCapacitorNeed
    pub max_warp_dist: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SensorKind {
    Radar,
    Ladar,
    Mag,
    Grav,
}

impl SensorKind {
    pub fn word(self) -> &'static str {
        match self {
            SensorKind::Radar => "radar",
            SensorKind::Ladar => "ladar",
            SensorKind::Mag => "mag",
            SensorKind::Grav => "grav",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Tgt {
    pub range: f64,
    pub scan_res: f64,
    pub locks: f64,
    /// signature radius over sensor strength, floored at 1.08; none without sensor strength
    pub probe_size: Option<f64>,
    pub sensor: (SensorKind, f64),
    scan_speed: f64,
}

impl Tgt {
    /// the seconds to lock a target of this signature radius
    pub fn lock_time(&self, sig: f64) -> f64 {
        lock_time_of(self.scan_res, sig, self.scan_speed)
    }
}

#[derive(Clone, Debug)]
pub struct Off {
    pub weapons: Vec<WeaponStat>,
    pub dps: f64,
    pub volley: f64,
    pub sustained: f64,
}

#[derive(Clone, Debug)]
pub struct Stats {
    pub res: Res,
    pub def: Def,
    pub cap: CapInputs,
    pub nav: Nav,
    pub tgt: Tgt,
    pub off: Off,
}

pub fn resists_of(c: &Calc, it: ItemId, ids: [i32; 4]) -> Resists {
    // the ids are in the order em, expl, kin, therm
    Resists { em: c.get(it, ids[0]), therm: c.get(it, ids[3]), kin: c.get(it, ids[2]), expl: c.get(it, ids[1]) }
}

/// the damage-profile weighted resonance: the fraction of raw damage that lands. The profile is normalised by its own total, as pyfa's
/// DamagePattern.effectivify does (eos/saveddata/damagePattern.py:244-254)
pub fn taken(res: &Resists, p: &Dmg) -> f64 {
    let tot = or(p[0] + p[1] + p[2] + p[3], 1.0);
    (res.em * p[0] + res.therm * p[1] + res.kin * p[2] + res.expl * p[3]) / tot
}

/// the effective-hit-point divider; pyfa `amount / (specificDivider or 1)`
pub fn ehp_divider(res: &Resists, p: &Dmg) -> f64 {
    or(taken(res, p), 1.0)
}

fn layer(hp: f64, res: Resists, p: &Dmg) -> Layer {
    Layer { hp, res, ehp: hp / ehp_divider(&res, p) }
}

const PASTE: &str = "Nanite Repair Paste";

/// the clip of a charge-fed module: how many cycles one magazine lasts
pub fn mag_of(c: &Calc, m: ItemId) -> f64 {
    let Some(ch) = c.items[m].other else { return 0.0 };
    let (cap, vol) = (c.get(m, attr::CAPACITY), c.get(ch, attr::VOLUME));
    if !(cap > 0.0) || !(vol > 0.0) {
        return 0.0;
    }
    let rate = or(c.get(m, 56), 1.0); // chargeRate: charges used per cycle
    1f64.max(((cap / vol + 1e-9).floor() / rate).floor())
}

/// the activation cycle of a module: the first active or target effect that names a duration attribute
pub fn cycle_of(c: &Calc, m: ItemId) -> Option<Cycle> {
    for eid in &c.items[m].effects {
        let Some(e) = c.db.effect(*eid) else { continue };
        if (e.1 != 1 && e.1 != 2) || e.2 == 0 {
            continue;
        }
        let dur = c.get(m, e.2 as i32) / 1000.0;
        if dur <= 0.0 {
            continue;
        }
        let cap = if e.3 != 0 { c.get(m, e.3 as i32) } else { 0.0 };
        let delay = 0f64.max(c.get(m, attr::REACTIVATION) / 1000.0);
        let mut out = Cycle {
            module: m,
            name: c.db.name(c.items[m].type_id),
            effect: e.0.clone(),
            dur,
            cap,
            rep: 0.0,
            layer: None,
            mag: 0.0,
            reload: 0.0,
            avg: dur + delay,
            delay,
        };
        let other = c.items[m].other;
        match e.0.as_str() {
            "shieldBoosting" | "fueledShieldBoosting" => {
                out.layer = Some(LayerKind::Shield);
                out.rep = c.get(m, attr::SHIELD_BOOST);
            }
            "armorRepair" | "fueledArmorRepair" => {
                out.layer = Some(LayerKind::Armor);
                out.rep = c.get(m, attr::ARMOR_REP);
                // ancillary repairers triple their output with nanite repair paste
                if let Some(o) = other
                    && c.db.name(c.items[o].type_id) == PASTE
                {
                    out.rep *= or(c.get(m, 1886), 1.0);
                }
            }
            "structureRepair" => {
                out.layer = Some(LayerKind::Hull);
                out.rep = c.get(m, attr::HULL_REP);
            }
            "powerBooster" => {
                if let Some(o) = other {
                    out.cap = -c.get(o, attr::CAP_BONUS);
                }
            }
            _ => {}
        }
        // magazine-fed cycles: cap boosters always, ancillary repairers when charged
        if other.is_some() && matches!(e.0.as_str(), "powerBooster" | "fueledShieldBoosting" | "fueledArmorRepair") {
            out.mag = mag_of(c, m);
            out.reload = 0f64.max(c.get(m, attr::RELOAD) / 1000.0);
            out.avg = avg_cycle(dur, out.mag, out.reload, delay);
        }
        return Some(out);
    }
    None
}

const DD_TITAN: [&str; 4] = ["superWeaponAmarr", "superWeaponCaldari", "superWeaponGallente", "superWeaponMinmatar"];
const DD_SINGLE: [&str; 5] = ["superWeaponAmarr", "superWeaponCaldari", "superWeaponGallente", "superWeaponMinmatar", "lightningWeapon"];
const DD_AREA: [&str; 5] = ["doomsdayBeamDOT", "doomsdaySlash", "doomsdayConeDOT", "doomsdayHOG", "debuffLance"];
/// pyfa Module.maxRange attribute chain (module.py:296-304)
const RANGE_ATTRS: [&str; 10] = [
    "maxRange",
    "shieldTransferRange",
    "powerTransferRange",
    "energyDestabilizationRange",
    "empFieldRange",
    "ecmBurstRange",
    "warpScrambleRange",
    "cargoScanRange",
    "shipScanRange",
    "surveyScanRange",
];

pub fn module_range(c: &Calc, m: ItemId) -> f64 {
    for n in RANGE_ATTRS {
        let id = c.db.attr_id(n);
        if id < 0 {
            continue;
        }
        let v = c.get(m, id);
        // burst projectors measure from the hull surface (module.py:305-308)
        if v != 0.0 && !v.is_nan() {
            return if c.db.name(c.items[m].type_id).to_lowercase().contains("burst projector") { v - c.get(c.ship, attr::RADIUS) } else { v };
        }
    }
    0.0
}

const MISSILE_OP: f64 = 3319.0;
const DEFENDER_MISSILES: f64 = 3323.0;
const MISSILE_DMG_MULT: i32 = 212;

fn shot_of(c: &Calc, src: ItemId, dm: f64) -> Dmg {
    [c.get(src, attr::EM) * dm, c.get(src, attr::THERM) * dm, c.get(src, attr::KIN) * dm, c.get(src, attr::EXPL) * dm]
}

pub fn weapon_of(c: &Calc, m: ItemId) -> Option<WeaponStat> {
    let it = &c.items[m];
    let marks: Vec<&str> = it.effects.iter().map(|e| c.db.effect(*e).map_or("", |e| e.0.as_str())).collect();
    let has = |n: &str| marks.contains(&n);
    let gname = c.db.group_name(it.group).to_lowercase();
    let turret = has("turretFitted");
    let launcher = has("launcherFitted");
    let vorton = has("ChainLightning");
    let smart = has("empWave");
    let dd = DD_SINGLE.iter().any(|n| has(n)) || DD_AREA.iter().any(|n| has(n));
    let ch = it.other;
    // bomb, breacher and structure launchers carry only useMissiles
    let use_m = has("useMissiles") && !launcher;
    let breacher = use_m && ch.is_some_and(|ch| c.get(ch, 5735) > 0.0); // the charge's dotDuration
    let guided = use_m && !breacher && gname.contains("guided bomb launcher");
    let bomb = use_m && !breacher && !guided && (gname.contains("bomb") || ch.is_some_and(|ch| c.get(ch, 107) > 0.0));
    if !turret && !launcher && !vorton && !smart && !dd && !breacher && !guided && !bomb {
        return None;
    }
    if c.get(m, 77) > 0.0 {
        return None; // mining lasers use turret hardpoints but are not weapons
    }
    let cyc = cycle_of(c, m)?;
    let self_dmg = smart || dd; // the damage lives on the module, not on a charge
    let mut dm = or(c.get(m, attr::DMG_MULT), 1.0);
    // spool-up (disintegrators): full spool by default
    let sp = if c.get(m, 2734) > 0.0 && c.get(m, 2733) > 0.0 { Some((c.get(m, 2733), c.get(m, 2734))) } else { None };
    if let Some(sp) = sp {
        let f = c.input.spool.unwrap_or(1.0).clamp(0.0, 1.0);
        dm *= 1.0 + sp.1.min(((sp.1 * f) / sp.0 - 1e-9).ceil() * sp.0);
    }
    let src = ch.unwrap_or(m);
    // Ballistic Control Systems and Guristas boosters raise the pilot's missileDamageMultiplier (attribute 212); pyfa applies the same
    // penalised multiplier to every charge that requires Missile Launcher Operation or Defender Missiles
    if launcher
        && let Some(ch) = ch
        && (c.items[ch].req.contains(&MISSILE_OP) || c.items[ch].req.contains(&DEFENDER_MISSILES))
    {
        dm *= or(c.get(c.char_, MISSILE_DMG_MULT), 1.0);
    }
    let mut shot = shot_of(c, src, dm);
    // doomsday pulses: damage-over-time and beam weapons hit every doomsdayDamageCycleTime for doomsdayDamageDuration
    let mut pulses = 1.0;
    if dd && !has("doomsdaySlash") {
        let (dur, sub) = (c.n(m, "doomsdayDamageDuration"), c.n(m, "doomsdayDamageCycleTime"));
        if dur != 0.0 && !dur.is_nan() && sub != 0.0 && !sub.is_nan() {
            pulses = 1f64.max(fu(dur / sub).floor());
        }
    }
    let mut breach = None;
    if breacher && let Some(ch) = ch {
        // breacher pods: pure damage ticking once a second, with a cap per tick (module.py:482-491)
        let abs = c.get(ch, 5736);
        let rel = c.get(ch, 5737) / 100.0;
        let ticks = fu(c.get(ch, 5735) / 1000.0).floor();
        breach = Some(Breacher { abs, rel, ticks });
        let q = (abs * ticks) / 4.0;
        shot = [q, q, q, q];
    }
    let volley = (shot[0] + shot[1] + shot[2] + shot[3]) * pulses;
    if pulses > 1.0 {
        shot = [shot[0] * pulses, shot[1] * pulses, shot[2] * pulses, shot[3] * pulses];
    }
    let cap = c.get(m, attr::CAPACITY);
    let vol = ch.map_or(0.0, |ch| c.get(ch, attr::VOLUME));
    let mag = if ch.is_some() && vol > 0.0 { 1f64.max((cap / vol + 1e-9).floor()) } else { 0.0 };
    let reload = c.get(m, attr::RELOAD) / 1000.0;
    let delay = cyc.delay;
    let sustained = volley / avg_cycle(cyc.dur, mag, reload, delay);
    let kind = if vorton {
        WeaponKind::Vorton
    } else if dd {
        WeaponKind::Doomsday
    } else if smart {
        WeaponKind::Smartbomb
    } else if breacher {
        WeaponKind::Breacher
    } else if guided {
        WeaponKind::GuidedBomb
    } else if bomb {
        WeaponKind::Bomb
    } else if turret {
        WeaponKind::Turret
    } else {
        WeaponKind::Launcher
    };
    let gun = turret && !vorton;
    let mut w = WeaponStat {
        kind,
        module: Some(m),
        drone: None,
        type_id: it.type_id,
        name: c.db.name(it.type_id),
        charge: ch.map_or(String::new(), |ch| c.db.name(c.items[ch].type_id)),
        count: 1.0,
        shot,
        cycle: cyc.dur,
        dps: volley / (cyc.dur + delay),
        sustained,
        volley,
        spool: sp,
        opt: if vorton {
            c.get(m, attr::MAX_RANGE)
        } else if smart {
            c.get(m, 99)
        } else if gun {
            c.get(m, attr::MAX_RANGE)
        } else {
            0.0
        },
        fall: if gun { c.get(m, attr::FALLOFF) } else { 0.0 },
        track: if gun { c.get(m, attr::TRACKING) } else { 0.0 },
        opt_sig: if gun { c.get(m, attr::OPT_SIG) } else { 0.0 },
        missile: None,
        pure: false,
        blast: None,
        dd: None,
        breacher: None,
        fighter: None,
        drone_speed: None,
        radius: None,
        cap_per_cycle: 0f64.max(cyc.cap),
        active: it.state >= 2,
    };
    if let Some(b) = breach {
        w.breacher = Some(b);
        w.pure = true;
    }
    if dd {
        let d = Dd {
            single: DD_SINGLE.iter().any(|n| has(n)),
            titan: DD_TITAN.iter().any(|n| has(n)),
            sig: c.get(m, attr::SIG),
            range: module_range(c, m),
            pulses,
        };
        w.opt = d.range;
        w.dd = Some(d);
    }
    if vorton {
        // vorton projectors use the module's own application attributes (application.py:163-174)
        w.missile = Some(Missile {
            vel: 0.0,
            range: 0.0,
            cloud: c.get(m, attr::AOE_CLOUD),
            aoe_vel: c.get(m, attr::AOE_VEL),
            drf: c.get(m, attr::AOE_DRF),
            delay: 0.0,
            mass: 0.0,
            agi: 0.0,
            fof: None,
        });
    } else if (launcher || bomb || guided || breacher)
        && let Some(ch) = ch
    {
        let vel = c.get(ch, attr::MISSILE_VEL);
        let delay = c.get(ch, attr::EXPLOSION_DELAY) / 1000.0;
        // only friend-or-foe missiles carry maxFOFTargetRange (the attribute's default is 200 km)
        let fof = if c.items[ch].base.contains_key(&2700) { c.get(ch, 2700) } else { 0.0 };
        let missile = Missile {
            vel,
            range: vel * delay,
            cloud: c.get(ch, attr::AOE_CLOUD),
            aoe_vel: c.get(ch, attr::AOE_VEL),
            drf: c.get(ch, attr::AOE_DRF),
            delay,
            mass: c.get(ch, attr::MASS),
            agi: c.get(ch, 70),
            fof: if fof > 0.0 { Some(fof) } else { None },
        };
        w.opt = if bomb || guided { missile_mean_range(&missile, 0.0) } else { missile_range(&missile, 0.0).lower };
        w.missile = Some(missile);
        if bomb {
            w.blast = Some(c.get(ch, 107));
        }
    }
    if ch.is_none() && !self_dmg {
        w.volley = 0.0;
        w.dps = 0.0;
        w.sustained = 0.0;
    }
    Some(w)
}

pub fn drone_weapon(c: &Calc, d: ItemId) -> Option<WeaponStat> {
    if c.n(d, "fighterSquadronMaxSize") > 0.0 {
        return None; // fighters: see fighter_weapons
    }
    let it = &c.items[d];
    let e = it.effects.iter().filter_map(|x| c.db.effect(*x)).find(|x| x.2 > 0 && x.1 == 2);
    let speed = if let Some(e) = e { c.get(d, e.2 as i32) / 1000.0 } else { c.get(d, attr::SPEED) / 1000.0 };
    let dm = or(c.get(d, attr::DMG_MULT), 1.0);
    let shot = shot_of(c, d, dm);
    let volley = shot[0] + shot[1] + shot[2] + shot[3];
    if volley <= 0.0 || speed <= 0.0 {
        return None;
    }
    let n = it.count.unwrap_or(1.0);
    Some(WeaponStat {
        kind: WeaponKind::Drone,
        module: None,
        drone: Some(d),
        type_id: it.type_id,
        name: c.db.name(it.type_id),
        charge: String::new(),
        count: n,
        shot,
        cycle: speed,
        dps: (volley * n) / speed,
        sustained: (volley * n) / speed,
        volley: volley * n,
        spool: None,
        opt: c.get(d, attr::MAX_RANGE),
        fall: c.get(d, attr::FALLOFF),
        track: c.get(d, attr::TRACKING),
        opt_sig: c.get(d, attr::OPT_SIG),
        missile: None,
        pure: false,
        blast: None,
        dd: None,
        breacher: None,
        fighter: None,
        drone_speed: Some(c.get(d, 37)),
        radius: Some(c.get(d, attr::RADIUS)),
        cap_per_cycle: 0.0,
        active: it.active.unwrap_or(false),
    })
}

/// the fighter abilities that deal damage (effects.py 6431, 6465, 6485; fighterAbility.py). A squadron is a drone stack whose `count` is
/// the squadron size; each ability becomes a weapon of its own (kind Fighter). Everything is read by attribute name, and a missing
/// attribute simply yields no ability.
struct Ability {
    prefix: &'static str,
    charges: bool,
    bomb: bool,
}
const FIGHTER_ABILITIES: [Ability; 3] = [
    Ability { prefix: "fighterAbilityAttackMissile", charges: false, bomb: false },
    Ability { prefix: "fighterAbilityMissiles", charges: true, bomb: false },
    Ability { prefix: "fighterAbilityLaunchBomb", charges: true, bomb: true },
];
/// fighterAbility.py NUM_SHOTS_MAPPING and REARM_TIME_MAPPING, keyed by fighterSquadronRole
fn fighter_shots(role: f64) -> f64 {
    match role as i64 {
        2 => 12.0,
        4 => 6.0,
        5 => 3.0,
        _ => 0.0,
    }
}
fn fighter_rearm_ms(role: f64) -> f64 {
    match role as i64 {
        2 => 4000.0,
        4 => 6000.0,
        5 => 20000.0,
        _ => 0.0,
    }
}

pub fn fighter_weapons(c: &Calc, f: ItemId) -> Vec<WeaponStat> {
    let it = &c.items[f];
    let max_size = c.n(f, "fighterSquadronMaxSize").floor();
    if !(max_size > 0.0) {
        return vec![];
    }
    let size = 0f64.max(max_size.min(it.count.unwrap_or(max_size).floor()));
    let has = |n: &str| {
        let id = c.db.attr_id(n);
        id > 0 && (it.base.contains_key(&id) || c.get(f, id) != 0.0)
    };
    let val = |n: &str, d: f64| if has(n) { c.n(f, n) } else { d };
    let role = c.n(f, "fighterSquadronRole").floor();
    let mut out = vec![];
    for ab in &FIGHTER_ABILITIES {
        let p = ab.prefix;
        let chg = it.other;
        if !(has(&format!("{p}DamageMultiplier")) || (ab.bomb && chg.is_some())) {
            continue; // dealsDamage
        }
        let cyc = val(&format!("{p}Duration"), 0.0) / 1000.0;
        if !(cyc > 0.0) || size <= 0.0 {
            continue;
        }
        let mult = val(&format!("{p}DamageMultiplier"), 1.0);
        let g = |suffix: &str, charge_attr: i32| {
            if ab.bomb { chg.map_or(0.0, |ch| c.get(ch, charge_attr)) } else { val(&format!("{p}Damage{suffix}"), 0.0) }
        };
        let shot: Dmg = [g("EM", attr::EM) * mult, g("Therm", attr::THERM) * mult, g("Kin", attr::KIN) * mult, g("Exp", attr::EXPL) * mult];
        let per = shot[0] + shot[1] + shot[2] + shot[3];
        if !(per > 0.0) {
            continue;
        }
        let squads = it.squads.unwrap_or(1.0);
        let volley = per * size * squads;
        let num_shots = if ab.charges { fighter_shots(role) } else { 0.0 };
        let reload = if ab.charges { (val("fighterRefuelingTime", 0.0) + fighter_rearm_ms(role) * num_shots) / 1000.0 } else { 0.0 };
        let sustained = if num_shots > 0.0 { volley / avg_cycle(cyc, num_shots, reload, 0.0) } else { volley / cyc };
        let fac =
            if has(&format!("{p}ReductionFactor")) { val(&format!("{p}ReductionFactor"), 0.0) } else { val(&format!("{p}DamageReductionFactor"), f64::NAN) };
        let sen = if has(&format!("{p}ReductionSensitivity")) {
            val(&format!("{p}ReductionSensitivity"), 0.0)
        } else {
            val(&format!("{p}DamageReductionSensitivity"), f64::NAN)
        };
        let rid = val(&format!("{p}ResistanceID"), 0.0).floor();
        let opt = or(val(&format!("{p}RangeOptimal"), 0.0), val(&format!("{p}Range"), 0.0));
        let fall = val(&format!("{p}RangeFalloff"), 0.0);
        let speed = c.get(f, 37);
        let radius = c.get(f, attr::RADIUS);
        out.push(WeaponStat {
            kind: WeaponKind::Fighter,
            module: None,
            drone: Some(f),
            type_id: it.type_id,
            name: format!("{} · {}", c.db.name(it.type_id), p.strip_prefix("fighterAbility").unwrap_or(p)),
            charge: chg.map_or(String::new(), |ch| c.db.name(c.items[ch].type_id)),
            count: size * squads,
            shot,
            cycle: cyc,
            volley,
            dps: volley / cyc,
            sustained,
            spool: None,
            opt,
            fall,
            track: 0.0,
            opt_sig: 0.0,
            missile: None,
            pure: false,
            blast: None,
            dd: None,
            breacher: None,
            cap_per_cycle: 0.0,
            active: it.active.unwrap_or(false),
            drone_speed: Some(speed),
            radius: Some(radius),
            fighter: Some(FighterInfo {
                prefix: p.to_string(),
                bomb: ab.bomb,
                speed,
                radius,
                opt,
                fall,
                er: if ab.bomb { chg.map_or(0.0, |ch| c.get(ch, attr::AOE_CLOUD)) } else { val(&format!("{p}ExplosionRadius"), 0.0) },
                ev: val(&format!("{p}ExplosionVelocity"), 0.0),
                drf: if fac.is_finite() && sen.is_finite() { aggregated_drf(fac, sen) } else { 1.0 },
                resist: if rid > 0.0 { Some(c.db.attr_name(rid as i32)) } else { None },
            }),
        });
    }
    out
}

/// Propulsion modules, applied the way pyfa's late-runtime handlers do (eos/effects.py Effect6730 moduleBonusMicrowarpdrive,
/// Effect6731 moduleBonusAfterburner), once per active module in fit order: the ship's mass grows by massAddition (later propulsion
/// modules see it), its maxVelocity is multiplied with stacking penalties (their own chain, shared with cloaks), and for a
/// microwarpdrive its signature radius grows by a penalised percent. The attributes `Calc::get` returns stay propulsion-free; these are
/// the figures with the propulsion on.
pub struct Propulsion {
    pub mods: Vec<ItemId>,
    pub speed: f64,
    pub mass: f64,
    pub sig: f64,
}

pub fn propulsion(c: &Calc) -> Option<Propulsion> {
    let mods: Vec<ItemId> = c
        .modules
        .iter()
        .copied()
        .filter(|m| {
            c.items[*m].kind == Kind::Module
                && c.items[*m].state >= 2
                && (c.has_effect(*m, "moduleBonusMicrowarpdrive") || c.has_effect(*m, "moduleBonusAfterburner"))
        })
        .collect();
    if mods.is_empty() {
        return None;
    }
    let (mut dm, mut ds, mut dg): (Vec<Extra>, Vec<Extra>, Vec<Extra>) = (vec![], vec![], vec![]);
    for m in &mods {
        dm.push(Extra { value: c.get(*m, attr::MASS_ADD), op: 2, pen: false, grp: None });
        let mass = c.get_with(c.ship, attr::MASS, &dm);
        ds.push(Extra {
            value: 1.0 + ((c.get(*m, attr::SPEED_FACTOR) * c.get(*m, attr::SPEED_BOOST_FACTOR)) / mass) / 100.0,
            op: 4,
            pen: true,
            grp: Some("postMul"),
        });
        if c.has_effect(*m, "moduleBonusMicrowarpdrive") {
            dg.push(Extra { value: c.get(*m, attr::SIG_BONUS), op: 6, pen: true, grp: None });
        }
    }
    Some(Propulsion {
        speed: c.get_with(c.ship, attr::MAX_VELOCITY, &ds),
        mass: c.get_with(c.ship, attr::MASS, &dm),
        sig: c.get_with(c.ship, attr::SIG, &dg),
        mods,
    })
}

/// Fit.maxTargets (eos/saveddata/fit.py:409-413): the pilot's side is 2 plus Target Management / Advanced Target Management, capped by
/// the hull's maxLockedTargets
pub fn max_targets(c: &Calc) -> f64 {
    let pilot = 2.0 + c.get(c.char_, attr::LOCKS);
    fu(pilot.min(c.get(c.ship, attr::LOCKS))).ceil()
}

/// Fit.maxTargetRange with the hull's maximumRangeCap clamp (ship.py:57-58)
pub fn target_range(c: &Calc) -> f64 {
    let r = c.get(c.ship, attr::TARGET_RANGE);
    if c.items[c.ship].base.contains_key(&attr::RANGE_CAP) { r.min(c.get(c.ship, attr::RANGE_CAP)) } else { r }
}

/// Fit.maxSpeed (fit.py:446-452): the speed limit an online Entosis Link imposes (effect 6163 passiveSpeedLimit) caps maxVelocity
pub fn speed_limit(c: &Calc) -> f64 {
    let mut lim = f64::INFINITY;
    for m in &c.modules {
        let it = &c.items[*m];
        if it.kind != Kind::Module || it.state < 1 || !it.base.contains_key(&attr::SPEED_LIMIT) {
            continue;
        }
        if c.has_effect(*m, "passiveSpeedLimit") {
            lim = lim.min(c.get(*m, attr::SPEED_LIMIT));
        }
    }
    lim
}

pub const MAX_LOCK_S: f64 = 30.0 * 60.0;

/// eos/calc.py:68-71 calculateLockTime: min(40000 / scanRes / asinh(sig)^2, 30 min); Fit.calculateLockTime falls back to scanSpeed / 1000 s
/// when scanRes is not above 0
pub fn lock_time_of(scan_res: f64, sig: f64, scan_speed: f64) -> f64 {
    if !(scan_res > 0.0) {
        return scan_speed / 1000.0;
    }
    if !(sig > 0.0) {
        return f64::INFINITY;
    }
    let a = sig.asinh();
    (40000.0 / scan_res / (a * a)).min(MAX_LOCK_S)
}

/// Fit.warpSpeed (fit.py:1381-1385): both factors fall back to 1 when missing or zero
pub fn warp_speed_of(base: f64, mult: f64) -> f64 {
    or(base, 1.0) * or(mult, 1.0)
}

/// passive shield recharge (Fit.calculateShieldRecharge): dS/dt = 10 C / T (sqrt(x) - x), x = S / C. The peak is 2.5 C / T at x = 0.25
pub fn shield_regen_at(cap: f64, t: f64, x: f64) -> f64 {
    if t > 0.0 { (10.0 * cap / t) * (x.max(0.0).sqrt() - x.max(0.0)) } else { 0.0 }
}

/// seconds to recharge from the fraction x0 to x1 (u = sqrt(x) obeys du/dt = 5 / T (1 - u))
pub fn shield_recharge_time(t: f64, x0: f64, x1: f64) -> f64 {
    if x1 <= x0 {
        0.0
    } else if x1 >= 1.0 {
        f64::INFINITY
    } else {
        -(t / 5.0) * ((1.0 - x1.sqrt()) / (1.0 - x0.sqrt())).ln()
    }
}

/// the time-averaged regeneration while the shield climbs from empty to the fraction x1 (hp/s)
pub fn shield_regen_avg_to(cap: f64, t: f64, x1: f64) -> f64 {
    let time = shield_recharge_time(t, 0.0, x1);
    if t > 0.0 && time > 0.0 && time.is_finite() { (x1 * cap) / time } else { 0.0 }
}

pub fn stats_of(c: &Calc, profile: &Dmg) -> Stats {
    let s = c.ship;
    let g = |a: i32| c.get(s, a);
    let fitted: Vec<ItemId> = c.modules.iter().copied().filter(|m| matches!(c.items[*m].kind, Kind::Module | Kind::Rig | Kind::Sub)).collect();
    let online: Vec<ItemId> = fitted.iter().copied().filter(|m| c.items[*m].kind != Kind::Module || c.items[*m].state >= 1).collect();

    // resources
    let sum = |items: &[ItemId], a: i32| items.iter().fold(0.0, |x, m| x + c.get(*m, a));
    let is_fighter = |d: ItemId| c.db.is_fighter(c.items[d].type_id);
    let flyers: Vec<ItemId> = c.drones.iter().copied().filter(|d| !is_fighter(*d)).collect();
    let squads: Vec<ItemId> = c.drones.iter().copied().filter(|d| is_fighter(*d)).collect();
    let count = |d: ItemId| c.items[d].count.unwrap_or(1.0);
    let bw_used = flyers.iter().filter(|d| c.items[**d].active.unwrap_or(false)).fold(0.0, |x, d| x + c.get(*d, attr::BW_NEED) * count(*d));
    let bay_used = flyers.iter().fold(0.0, |x, d| x + c.get(*d, attr::VOLUME) * count(*d));
    let nsq = |l: &[ItemId]| l.iter().fold(0.0, |x, d| x + c.items[*d].squads.unwrap_or(1.0));
    let cls = |names: &[&str]| nsq(&squads.iter().copied().filter(|d| names.iter().any(|n| c.n(*d, n) > 0.0)).collect::<Vec<_>>());
    let fighters = Fighters {
        tubes: (nsq(&squads), g(2216)),
        light: (cls(&["fighterSquadronIsLight", "fighterSquadronIsStandupLight"]), g(2217) + g(2737)),
        support: (cls(&["fighterSquadronIsSupport", "fighterSquadronIsStandupSupport"]), g(2218) + g(2738)),
        heavy: (cls(&["fighterSquadronIsHeavy", "fighterSquadronIsStandupHeavy"]), g(2219) + g(2739)),
        bay: (squads.iter().fold(0.0, |x, d| x + c.get(*d, attr::VOLUME) * count(*d) * c.items[*d].squads.unwrap_or(1.0)), g(2055)),
        squadrons: nsq(&squads),
    };
    let slot_count = |k: crate::data::Slot| {
        c.modules.iter().filter(|m| c.items[**m].slot_index.and_then(|i| c.input.modules.get(i)).is_some_and(|x| x.slot == k)).count() as f64
    };
    let has = |m: ItemId, n: &str| c.has_effect(m, n);
    use crate::data::Slot;
    let res = Res {
        cpu: (sum(&online, attr::CPU), g(attr::CPU_OUT)),
        pg: (sum(&online, attr::PG), g(attr::PG_OUT)),
        cal: (sum(&fitted.iter().copied().filter(|m| c.items[*m].kind == Kind::Rig).collect::<Vec<_>>(), attr::RIG_COST), g(attr::CALIBRATION)),
        bw: (bw_used, g(attr::DRONE_BW)),
        bay: (bay_used, g(attr::DRONE_BAY)),
        slots: Slots {
            high: (slot_count(Slot::High), g(attr::HI)),
            mid: (slot_count(Slot::Mid), g(attr::MED)),
            low: (slot_count(Slot::Low), g(attr::LOW)),
            rig: (slot_count(Slot::Rig), g(attr::RIGS)),
            sub: (slot_count(Slot::Sub), g(1367)),
        },
        turrets: (fitted.iter().filter(|m| has(**m, "turretFitted")).count() as f64, g(attr::TURRETS)),
        launchers: (fitted.iter().filter(|m| has(**m, "launcherFitted")).count() as f64, g(attr::LAUNCHERS)),
        max_drones: c.get(c.char_, attr::MAX_DRONES).floor(),
        drone_range: c.get(c.char_, attr::DRONE_RANGE),
        fighters,
    };

    // defence
    let shield = layer(g(attr::SHIELD_CAP), resists_of(c, s, attr::SH_RES), profile);
    // active Reactive Armor Hardeners adapt to the profile (pyfa Effect4928)
    let armor = layer(g(attr::ARMOR_HP), if rah_modules(c).is_empty() { resists_of(c, s, attr::AR_RES) } else { armor_with_rahs(c, profile) }, profile);
    let hull = layer(g(attr::HP), resists_of(c, s, attr::HU_RES), profile);
    let t = g(attr::SHIELD_RECH) / 1000.0;
    let mut cycles: Vec<Cycle> = vec![];
    for m in &c.modules {
        if c.items[*m].kind != Kind::Module || c.items[*m].state < 2 {
            continue;
        }
        if let Some(cy) = cycle_of(c, *m) {
            cycles.push(cy);
        }
    }
    let (mut rep_shield, mut rep_armor, mut rep_hull, mut cap_rep) = (0.0, 0.0, 0.0, 0.0);
    for cy in &cycles {
        if let Some(l) = cy.layer {
            match l {
                LayerKind::Shield => rep_shield += cy.rep / cy.avg,
                LayerKind::Armor => rep_armor += cy.rep / cy.avg,
                LayerKind::Hull => rep_hull += cy.rep / cy.avg,
            }
            cap_rep += cy.cap / cy.avg;
        }
    }
    let (cap_c, cap_t) = (g(attr::CAP_CAP), g(attr::CAP_RECH) / 1000.0);
    let use_ = cycles.iter().fold(0.0, |x, cy| x + cy.cap / cy.avg);

    // navigation
    let (mass, v0, sig, ag) = (g(attr::MASS), g(attr::MAX_VELOCITY), g(attr::SIG), g(attr::AGILITY));
    let pr = propulsion(c);
    let speed_prop = pr.as_ref().map_or(v0, |p| p.speed);
    let mass_prop = pr.as_ref().map_or(mass, |p| p.mass);
    let sig_prop = pr.as_ref().map_or(sig, |p| p.sig);
    let align = |m: f64| (std::f64::consts::LN_2 * 2.0 * m * ag) / 1e6;
    let kinds = [SensorKind::Radar, SensorKind::Ladar, SensorKind::Mag, SensorKind::Grav];
    let sensors: Vec<(SensorKind, f64)> = kinds.iter().zip(attr::SENSOR).map(|(k, a)| (*k, g(a))).collect();
    let sensor = sensors.iter().copied().fold(sensors[0], |a, b| if b.1 > a.1 { b } else { a });
    let scan_res = g(attr::SCAN_RES);

    // offence
    let mut weapons: Vec<WeaponStat> = vec![];
    for m in &c.modules {
        if c.items[*m].kind == Kind::Module
            && let Some(w) = weapon_of(c, *m)
        {
            weapons.push(w);
        }
    }
    for d in &c.drones {
        if let Some(w) = drone_weapon(c, *d) {
            weapons.push(w);
        }
        weapons.extend(fighter_weapons(c, *d));
    }
    let live: Vec<&WeaponStat> = weapons.iter().filter(|w| w.active && w.dps > 0.0).collect();
    let off = Off {
        dps: live.iter().fold(0.0, |x, w| x + w.dps),
        volley: live.iter().fold(0.0, |x, w| x + w.volley),
        sustained: live.iter().fold(0.0, |x, w| x + w.sustained),
        weapons: weapons.clone(),
    };

    Stats {
        res,
        def: Def {
            shield,
            armor,
            hull,
            ehp: shield.ehp + armor.ehp + hull.ehp,
            shield_regen_peak: if t > 0.0 { shield_regen_at(shield.hp, t, 0.25) } else { 0.0 },
            shield_regen_avg25: if t > 0.0 { shield_regen_avg_to(shield.hp, t, 0.25) } else { 0.0 },
            rep_shield,
            rep_armor,
            rep_hull,
            cap_per_sec_rep: cap_rep,
        },
        cap: CapInputs { capacity: cap_c, recharge_t: cap_t, peak_regen: if cap_t > 0.0 { (2.5 * cap_c) / cap_t } else { 0.0 }, use_, cycles },
        nav: Nav {
            speed: v0.min(speed_limit(c)),
            speed_prop,
            mass,
            mass_prop,
            align: align(mass),
            align_prop: align(mass_prop),
            sig,
            sig_prop,
            warp: warp_speed_of(g(attr::BASE_WARP), g(attr::WARP_MULT)),
            max_warp_dist: if g(attr::WARP_CAP_NEED) != 0.0 { g(attr::CAP_CAP) / (mass * g(attr::WARP_CAP_NEED)) } else { 0.0 },
            prop: pr.as_ref().map(|p| p.mods.iter().map(|m| c.db.name(c.items[*m].type_id)).collect::<Vec<_>>().join(" + ")),
        },
        tgt: Tgt {
            range: target_range(c),
            scan_res,
            locks: max_targets(c),
            probe_size: if sensor.1 != 0.0 { Some((sig / sensor.1).max(1.08)) } else { None },
            sensor,
            scan_speed: g(attr::SCAN_SPEED),
        },
        off,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// the numbers are python's: `40000 / res / asinh(sig) ** 2`
    #[test]
    fn lock_time_follows_the_formula_and_its_edges() {
        let near = |a: f64, b: f64| assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} vs {b}");
        near(lock_time_of(1.0, 100.0, 5000.0), 1424.8854624310975); // a resolution of 1 is still a resolution
        near(lock_time_of(250.0, 100.0, 5000.0), 5.6995418497243895);
        near(lock_time_of(0.5, 100.0, 5000.0), MAX_LOCK_S); // 2849.77 s, held at half an hour
        near(lock_time_of(0.0, 100.0, 5000.0), 5.0); // no resolution: the scan speed over a thousand
        near(lock_time_of(-3.0, 100.0, 5000.0), 5.0);
        near(lock_time_of(f64::NAN, 100.0, 5000.0), 5.0);
        assert_eq!(lock_time_of(250.0, 0.0, 5000.0), f64::INFINITY);
        assert_eq!(lock_time_of(250.0, -4.0, 5000.0), f64::INFINITY);
        assert_eq!(lock_time_of(250.0, f64::NAN, 5000.0), f64::INFINITY);
    }

    /// pyfa getCycleParameters: a clip of n cycles and a reload r, with a reactivation delay f that a reload no longer than it hides in
    #[test]
    fn the_average_cycle_spreads_the_reload_over_the_clip() {
        assert_eq!(avg_cycle(5.0, 4.0, 10.0, 2.0), 5.0 + (2.0 * 3.0 + 10.0) / 4.0); // 9
        assert_eq!(avg_cycle(5.0, 4.0, 10.0, 0.0), 7.5);
        assert_eq!(avg_cycle(5.0, 4.0, 2.0, 2.0), 7.0); // the reload fits inside the delay
        assert_eq!(avg_cycle(5.0, 4.0, 0.0, 2.0), 7.0); // nothing to reload
        assert_eq!(avg_cycle(5.0, 0.0, 10.0, 2.0), 7.0); // no clip
        assert_eq!(avg_cycle(5.0, f64::NAN, 10.0, 2.0), 7.0);
    }

    /// the fraction of raw damage that lands: the profile weighs the four resonances and is taken by its own total; a profile of nothing
    /// weighs nothing
    #[test]
    fn a_damage_profile_is_weighed_by_its_own_total() {
        let res = Resists { em: 0.5, therm: 0.6, kin: 0.7, expl: 0.8 };
        assert_eq!(taken(&res, &[1.0, 1.0, 1.0, 1.0]), 0.65);
        assert_eq!(taken(&res, &[4.0, 4.0, 4.0, 4.0]), 0.65);
        assert!((taken(&res, &[1.0, 0.0, 0.0, 3.0]) - (0.5 + 0.8 * 3.0) / 4.0).abs() < 1e-15);
        assert_eq!(taken(&res, &[0.0; 4]), 0.0);
    }

    /// the time to recharge from x0 to x1 of the shield: u = sqrt(x) obeys du/dt = 5 / T (1 - u), so t = -T / 5 ln((1 - u1) / (1 - u0));
    /// the values are python's
    #[test]
    fn shield_recharge_time_follows_its_equation() {
        let near = |a: f64, b: f64| assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} vs {b}");
        near(shield_recharge_time(100.0, 0.0, 0.25), 13.862943611198906);
        near(shield_recharge_time(100.0, 0.25, 0.75), 26.339157938496328);
        near(shield_recharge_time(100.0, 0.0, 0.99), 105.91615878240857);
        assert_eq!(shield_recharge_time(100.0, 0.5, 0.5), 0.0);
        assert_eq!(shield_recharge_time(100.0, 0.5, 0.25), 0.0);
        assert_eq!(shield_recharge_time(100.0, 0.0, 1.0), f64::INFINITY);
        assert_eq!(shield_recharge_time(100.0, 0.0, 1.2), f64::INFINITY);
    }
}
