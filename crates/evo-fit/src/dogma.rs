//! The attribute evaluator: a data-driven re-implementation of EVE's dogma. Every item (the hull, the pilot, the skills, the implants, the
//! modules, the charges, the drones) carries the attributes of its type; the effects that are switched on contribute modifiers, which are
//! resolved to concrete (target, attribute) edges and evaluated in operation order with stacking penalties.
//!
//! operations (CCP's numbering): -1 preAssign, 0 preMul, 1 preDiv, 2 modAdd, 3 modSub, 4 postMul, 5 postDiv, 6 postPercent, 7 postAssign.
//! domains: 0 ship, 1 char, 2 the item itself, 3 the other (charge and module), 4 target.
//! functions: 0 item, 1 location, 2 location and group, 3 location and skill, 4 owner and skill.
//!
//! This is eve's `src/lib/fit/dogma.ts` carried over line by line, items kept in the order eve keeps them (the order of floating-point
//! additions follows it), and checked against it on hundreds of fits.

use crate::data::{FitDb, RawAttr, Slot};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};

/// dogma attribute ids the engine reads (ids are CCP's constants)
pub mod attr {
    pub const MASS: i32 = 4;
    pub const CAPACITY: i32 = 38;
    pub const VOLUME: i32 = 161;
    pub const RADIUS: i32 = 162;
    pub const HP: i32 = 9;
    pub const CPU_OUT: i32 = 48;
    pub const CPU: i32 = 50;
    pub const PG_OUT: i32 = 11;
    pub const PG: i32 = 30;
    pub const CAP_NEED: i32 = 6;
    pub const DURATION: i32 = 73;
    pub const SPEED: i32 = 51;
    pub const MAX_RANGE: i32 = 54;
    pub const FALLOFF: i32 = 158;
    pub const TRACKING: i32 = 160;
    pub const OPT_SIG: i32 = 620;
    pub const DMG_MULT: i32 = 64;
    pub const EM: i32 = 114;
    pub const EXPL: i32 = 116;
    pub const KIN: i32 = 117;
    pub const THERM: i32 = 118;
    pub const SKILL_LEVEL: i32 = 280;
    pub const EXPLOSION_DELAY: i32 = 281;
    pub const HI: i32 = 14;
    pub const MED: i32 = 13;
    pub const LOW: i32 = 12;
    pub const RIGS: i32 = 1137;
    pub const TURRETS: i32 = 102;
    pub const LAUNCHERS: i32 = 101;
    pub const CALIBRATION: i32 = 1132;
    pub const RIG_COST: i32 = 1153;
    pub const MAX_VELOCITY: i32 = 37;
    pub const AGILITY: i32 = 70;
    pub const SIG: i32 = 552;
    pub const SCAN_RES: i32 = 564;
    pub const TARGET_RANGE: i32 = 76;
    pub const LOCKS: i32 = 192;
    pub const WARP_MULT: i32 = 600;
    pub const BASE_WARP: i32 = 1281;
    pub const SHIELD_CAP: i32 = 263;
    pub const SHIELD_RECH: i32 = 479;
    pub const ARMOR_HP: i32 = 265;
    pub const CAP_CAP: i32 = 482;
    pub const CAP_RECH: i32 = 55;
    pub const SHIELD_BOOST: i32 = 68;
    pub const ARMOR_REP: i32 = 84;
    pub const HULL_REP: i32 = 83;
    /// em, expl, kin, therm
    pub const SH_RES: [i32; 4] = [271, 272, 273, 274];
    pub const AR_RES: [i32; 4] = [267, 268, 269, 270];
    pub const HU_RES: [i32; 4] = [113, 111, 109, 110];
    pub const SENSOR: [i32; 4] = [208, 209, 210, 211]; // radar, ladar, magnetometric, gravimetric
    pub const DRONE_BW: i32 = 1271;
    pub const DRONE_BAY: i32 = 283;
    pub const MAX_DRONES: i32 = 352;
    pub const SPEED_FACTOR: i32 = 20;
    pub const SPEED_BOOST_FACTOR: i32 = 567;
    pub const MASS_ADD: i32 = 796;
    pub const SIG_BONUS: i32 = 554;
    pub const AOE_CLOUD: i32 = 654;
    pub const AOE_VEL: i32 = 653;
    pub const AOE_DRF: i32 = 1353;
    pub const MISSILE_VEL: i32 = 37;
    pub const CAP_BONUS: i32 = 67;
    pub const RELOAD: i32 = 1795;
    pub const REQ: [i32; 6] = [182, 183, 184, 1285, 1289, 1290];
    pub const BW_NEED: i32 = 1272;
    pub const REACTIVATION: i32 = 669;
    pub const WARP_CAP_NEED: i32 = 153;
    pub const SCAN_SPEED: i32 = 79;
    pub const SPEED_LIMIT: i32 = 2033;
    pub const RANGE_CAP: i32 = 797;
    pub const DRONE_RANGE: i32 = 458;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Ship,
    Char,
    Skill,
    Implant,
    Module,
    Rig,
    Sub,
    Charge,
    Drone,
    Mode,
    Fleet,
}

/// how far a module is switched on: 0 offline, 1 online, 2 active, 3 overheated
pub type ModState = u8;

// ---- what a fit is made of ---------------------------------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Mutation {
    /// the mutaplasmid type
    pub m: u32,
    /// the roll of each attribute across the mutaplasmid's range, 0..1 (0.5 when absent)
    #[serde(default)]
    pub r: BTreeMap<i32, f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ModuleIn {
    pub slot: Slot,
    #[serde(rename = "type")]
    pub type_id: u32,
    pub state: ModState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charge: Option<u32>,
    /// socket position inside its rack, counting empty sockets
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<u32>,
    #[serde(default, rename = "mut", skip_serializing_if = "Option::is_none")]
    pub mutation: Option<Mutation>,
}

/// drones: `count` flyers. fighters: `count` per squadron, `squads` squadrons of that type
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DroneIn {
    #[serde(rename = "type")]
    pub type_id: u32,
    pub count: f64,
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub squads: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Buff {
    pub id: u32,
    pub value: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Skills {
    /// the level of every skill
    pub all: f64,
    /// a level for single skills
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub over: HashMap<u32, f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FitInput {
    pub ship: u32,
    #[serde(default)]
    pub modules: Vec<ModuleIn>,
    #[serde(default)]
    pub drones: Vec<DroneIn>,
    #[serde(default)]
    pub implants: Vec<u32>,
    /// enabled booster side-effect effect ids (none by default, as in the game)
    #[serde(default, rename = "boosterSide", skip_serializing_if = "Option::is_none")]
    pub booster_side: Option<Vec<u32>>,
    /// 0..1, how far a spooling weapon has spooled (default all the way)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool: Option<f64>,
    /// tactical destroyer mode (the type id of the "<hull> ... Mode" item)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<u32>,
    /// fleet command-burst buffs that affect this fit
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buffs: Vec<Buff>,
    pub skills: Skills,
}

impl FitInput {
    pub fn new(ship: u32) -> FitInput {
        FitInput {
            ship,
            modules: vec![],
            drones: vec![],
            implants: vec![],
            booster_side: None,
            spool: None,
            mode: None,
            buffs: vec![],
            skills: Skills { all: 5.0, over: HashMap::new() },
        }
    }
}

pub type ItemId = usize;

#[derive(Clone, Debug)]
pub struct Item {
    pub type_id: u32,
    pub kind: Kind,
    pub state: ModState,
    pub group: u32,
    pub base: BTreeMap<i32, f64>,
    /// the skills the item asks for
    pub req: Vec<f64>,
    pub effects: Vec<u32>,
    /// the charge of a module, the module of a charge
    pub other: Option<ItemId>,
    /// the position in `FitInput::modules`
    pub slot_index: Option<usize>,
    /// a drone stack (fighters: per squadron)
    pub count: Option<f64>,
    /// fighter squadrons of this type
    pub squads: Option<f64>,
    pub active: Option<bool>,
}

#[derive(Clone, Copy, Debug)]
enum Src {
    Item(ItemId),
    /// a value that stands alone (see `Calc::get_with`)
    Lit(f64),
}

#[derive(Clone, Debug)]
struct Mod {
    src: Src,
    src_attr: i32,
    op: i32,
    pen: bool,
    direct: bool,
    grp: Option<&'static str>,
}

// ---- stacking ----------------------------------------------------------------------------------------------------------------------------

/// pyfa's stacking-penalty groups (eos/modifiedAttributeDict.py multiply() and __calculateValue): every penalised multiplier of an
/// attribute goes into the list of its penalty group (default "default"), whatever its operation, and each group is chained on its own.
/// Only effects that pass an explicit penaltyGroup leave "default"; this is that list, effect id to group, and (effect id, operation) to
/// group for the effects that use two.
const BY_ID_OP: &[(u32, i32, &str)] = &[(6582, 6, "postPercent"), (6582, 4, "postMul"), (6658, 0, "preMul"), (6658, 6, "postPerc")];
const BY_ID: &[(u32, &str)] = &[
    (607, "postMul"),
    (854, "PostMul"),
    (2302, "preMul"),
    (2645, "PostMul"),
    (3001, "postPerc"),
    (3993, "postMul"),
    (3995, "postMul"),
    (4002, "postMul"),
    (4003, "postMul"),
    (4017, "postMul"),
    (4018, "postMul"),
    (4019, "postMul"),
    (4020, "postMul"),
    (4021, "postMul"),
    (4022, "postMul"),
    (4023, "postMul"),
    (4057, "postMul"),
    (4058, "postMul"),
    (4059, "postMul"),
    (4060, "postMul"),
    (4061, "postMul"),
    (4062, "postMul"),
    (4063, "postMul"),
    (4086, "postMul"),
    (4088, "postMul"),
    (4089, "postMul"),
    (4906, "postMul"),
    (4928, "preMul"),
    (4961, "postMul"),
    (5440, "postMul"),
    (5912, "postMul"),
    (5914, "postMul"),
    (5915, "postMul"),
    (5916, "postMul"),
    (5917, "postMul"),
    (5918, "postMul"),
    (5919, "postMul"),
    (5920, "postMul"),
    (5921, "postMul"),
    (5922, "postMul"),
    (5923, "postMul"),
    (5924, "postMul"),
    (5925, "postMul"),
    (5926, "postMul"),
    (5927, "postMul"),
    (5929, "postMul"),
    (6484, "postMul"),
    (6566, "postMul"),
    (6730, "postMul"),
    (6731, "postMul"),
    (8108, "postMul"),
    (8109, "postMul"),
    (8113, "postMul"),
    (8114, "postMul"),
    (11947, "postMul"),
    (11948, "postMul"),
    (11953, "postMul"),
    (12838, "postMul"),
    (12839, "postMul"),
];

fn group_of(eid: u32, op: i32) -> &'static str {
    if let Some((_, _, g)) = BY_ID_OP.iter().find(|(e, o, _)| *e == eid && *o == op) {
        return g;
    }
    BY_ID.iter().find(|(e, _)| *e == eid).map_or("default", |(_, g)| g)
}

/// penalty exemptions: bonuses from these never stack-penalise
fn exempt(k: Kind) -> bool {
    matches!(k, Kind::Ship | Kind::Skill | Kind::Implant | Kind::Sub | Kind::Char | Kind::Charge | Kind::Mode)
}

/// cpu and power use and output are rounded to 2 dp (half-even, as python does)
fn round2(attr: i32) -> bool {
    matches!(attr, 50 | 30 | 48 | 11)
}

/// JavaScript's `Math.round`: halves go up
pub fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

pub fn round_half_even2(v: f64) -> f64 {
    let x = v * 100.0;
    let r = js_round(x);
    let tie = (x - x.trunc()).abs() == 0.5;
    (if tie && r % 2.0 != 0.0 { r - 1.0 } else { r }) / 100.0
}

fn is_side_effect(name: &str) -> bool {
    // /^booster(?!Modify).*Penalty/
    name.strip_prefix("booster").is_some_and(|rest| !rest.starts_with("Modify") && rest.contains("Penalty"))
}

fn penalised_op(op: i32) -> bool {
    matches!(op, 0 | 1 | 4 | 5 | 6)
}

/// exp(-(i/2.67)^2): the effectiveness of the i-th strongest modifier
pub fn penalty(i: f64) -> f64 {
    let t = i / 2.67;
    (-(t * t)).exp()
}

/// bonuses (above 1) and maluses (below 1) form separate chains, the strongest first
pub fn stack(mults: &[f64]) -> f64 {
    let mut up: Vec<f64> = mults.iter().copied().filter(|m| *m > 1.0).collect();
    let mut dn: Vec<f64> = mults.iter().copied().filter(|m| *m < 1.0).collect();
    up.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    dn.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut r = 1.0;
    for (i, m) in up.iter().enumerate() {
        r *= 1.0 + (m - 1.0) * penalty(i as f64);
    }
    for (i, m) in dn.iter().enumerate() {
        r *= 1.0 + (m - 1.0) * penalty(i as f64);
    }
    r
}

/// a synthetic modifier folded into one evaluation (see `Calc::get_with`): `value` is the source attribute (a percent for operation 6, a
/// factor for 4, 5, 0 and 1, an amount for 2 and 3)
pub struct Extra {
    pub value: f64,
    pub op: i32,
    pub pen: bool,
    pub grp: Option<&'static str>,
}

/// the effects pyfa hand-codes and CCP ships without modifierInfo (the server runs them), applied while the module is active:
/// (target, modified attribute, source attribute on the module, operation, penalised, only without a charge, penalty group).
/// Target "ship" is the hull, "self" the carrying item, "g:<name>" the fitted modules of that group.
struct HandRule {
    target: String,
    attr: String,
    by: String,
    op: i32,
    pen: bool,
    bare: bool,
    grp: Option<&'static str>,
}

fn rule(target: &str, attr: &str, by: &str, op: i32, pen: bool, bare: bool, grp: Option<&'static str>) -> HandRule {
    HandRule { target: target.into(), attr: attr.into(), by: by.into(), op, pen, bare, grp }
}

fn hand_rules(effect: &str) -> Option<Vec<HandRule>> {
    let dd_self = || {
        vec![rule("ship", "maxVelocity", "speedFactor", 6, true, false, None), rule("ship", "warpScrambleStatus", "siegeModeWarpStatus", 2, false, false, None)]
    };
    Some(match effect {
        "entosisLink" => ["Gravimetric", "Ladar", "Magnetometric", "Radar"]
            .iter()
            .map(|t| rule("ship", &format!("scan{t}Strength"), &format!("scan{t}StrengthPercent"), 6, true, false, None))
            .collect(),
        "microJumpDrive" => vec![rule("ship", "signatureRadius", "signatureRadiusBonusPercent", 6, false, false, None)],
        "microJumpPortalDrive" | "microJumpPortalDriveCapital" => vec![rule("ship", "signatureRadius", "signatureRadiusBonusPercent", 6, true, false, None)],
        "emergencyHullEnergizer" => [("em", "Em"), ("thermal", "Thermal"), ("kinetic", "Kinetic"), ("explosive", "Explosive")]
            .iter()
            .map(|(t, c)| rule("ship", &format!("{t}DamageResonance"), &format!("hull{c}DamageResonance"), 4, true, false, Some("postMul")))
            .collect(),
        "superWeaponAmarr"
        | "superWeaponCaldari"
        | "superWeaponGallente"
        | "superWeaponMinmatar"
        | "doomsdaySlash"
        | "doomsdayBeamDOT"
        | "doomsdayConeDOT"
        | "doomsdayHOG"
        | "debuffLance" => dd_self(),
        "fighterAbilityMicroWarpDrive" => vec![
            rule("self", "maxVelocity", "fighterAbilityMicroWarpDriveSpeedBonus", 6, true, false, None),
            rule("self", "signatureRadius", "fighterAbilityMicroWarpDriveSignatureRadiusBonus", 6, true, false, None),
        ],
        "warpDisruptSphere" => vec![
            rule("ship", "mass", "massBonusPercentage", 6, false, true, None),
            rule("ship", "signatureRadius", "signatureRadiusBonus", 6, false, true, None),
            rule("g:Propulsion Module", "speedBoostFactor", "speedBoostFactorBonus", 6, false, true, None),
            rule("g:Propulsion Module", "speedFactor", "speedFactorBonus", 6, false, true, None),
        ],
        _ => return None,
    })
}

fn op_of(name: &str) -> i32 {
    match name {
        "PreAssign" => -1,
        "PreMul" => 0,
        "PreDiv" => 1,
        "ModAdd" => 2,
        "ModSub" => 3,
        "PostMul" => 4,
        "PostDiv" => 5,
        "PostPercent" => 6,
        "PostAssign" => 7,
        _ => 6,
    }
}

// ---- the evaluator -----------------------------------------------------------------------------------------------------------------------

pub struct Calc<'a> {
    pub db: &'a FitDb,
    pub input: FitInput,
    pub items: Vec<Item>,
    pub ship: ItemId,
    pub char_: ItemId,
    /// every fitted item, in fit order: modules, rigs and subsystems
    pub modules: Vec<ItemId>,
    pub drones: Vec<ItemId>,
    by: Vec<HashMap<i32, Vec<Mod>>>,
    memo: RefCell<Vec<HashMap<i32, f64>>>,
    busy: RefCell<HashSet<(ItemId, i32)>>,
    fleet: Vec<(ItemId, u32)>,
}

/// what the building of the modifier edges asks for again and again
struct Build {
    loc: HashMap<ItemId, Vec<ItemId>>,
    owned: Option<Vec<ItemId>>,
    requiring: HashMap<(u8, ItemId, i64), Vec<ItemId>>,
}

impl<'a> Calc<'a> {
    pub fn new(db: &'a FitDb, input: &FitInput) -> Calc<'a> {
        let mut c = Calc {
            db,
            input: input.clone(),
            items: vec![],
            ship: 0,
            char_: 0,
            modules: vec![],
            drones: vec![],
            by: vec![],
            memo: RefCell::new(vec![]),
            busy: RefCell::new(HashSet::new()),
            fleet: vec![],
        };
        c.char_ = c.mk(1373, Kind::Char, 0);
        c.items[c.char_].effects = vec![];
        c.ship = c.mk(input.ship, Kind::Ship, 1);
        for id in db.skill_ids() {
            let s = c.mk(*id, Kind::Skill, 1);
            let level = input.skills.over.get(id).copied().unwrap_or(input.skills.all);
            c.items[s].base.insert(attr::SKILL_LEVEL, level);
        }
        for id in &input.implants {
            if db.type_(*id).is_some() {
                c.mk(*id, Kind::Implant, 1);
            }
        }
        if let Some(mode) = input.mode
            && db.type_(mode).is_some()
        {
            c.mk(mode, Kind::Mode, 1);
        }
        for (i, m) in input.modules.iter().enumerate() {
            if db.type_(m.type_id).is_none() {
                continue;
            }
            let kind = match m.slot {
                Slot::Rig => Kind::Rig,
                Slot::Sub => Kind::Sub,
                _ => Kind::Module,
            };
            // abyssal mutation: the output type supplies the effects, the rolled attributes override
            let result = m.mutation.as_ref().and_then(|mu| db.muta_result(mu.m, m.type_id));
            let it = c.mk(result.unwrap_or(m.type_id), kind, if kind == Kind::Module { m.state } else { 1 });
            if let (Some(_), Some(mu)) = (result, &m.mutation) {
                let ranges = db.raw.muta.get(&mu.m).map(|x| &x.a);
                let base = &db.type_(m.type_id).expect("checked above").7;
                for (a, (lo, hi)) in ranges.into_iter().flatten() {
                    let Some(b) = base.get(a) else { continue };
                    let f = mu.r.get(a).copied().unwrap_or(0.5).clamp(0.0, 1.0);
                    let (lo, hi) = (js_round(lo * 1000.0) / 1000.0, js_round(hi * 1000.0) / 1000.0);
                    c.items[it].base.insert(*a, if *b == 0.0 { 0.0 } else { b * (lo + f * (hi - lo)) });
                }
            }
            c.items[it].slot_index = Some(i);
            if let Some(ch) = m.charge
                && db.type_(ch).is_some()
            {
                let st = if c.items[it].state >= 1 { 1 } else { 0 };
                let cid = c.mk(ch, Kind::Charge, st);
                c.items[cid].other = Some(it);
                c.items[it].other = Some(cid);
            }
            c.modules.push(it);
        }
        for d in &input.drones {
            if db.type_(d.type_id).is_none() {
                continue;
            }
            let it = c.mk(d.type_id, Kind::Drone, if d.active { 2 } else { 0 });
            c.items[it].count = Some(d.count);
            c.items[it].active = Some(d.active);
            if db.is_fighter(d.type_id) {
                c.items[it].squads = Some(d.squads.unwrap_or(1.0));
            }
            c.drones.push(it);
        }
        c.buffs();
        c.build();
        let n = c.items.len();
        *c.memo.borrow_mut() = vec![HashMap::new(); n];
        c
    }

    fn mk(&mut self, type_id: u32, kind: Kind, state: ModState) -> ItemId {
        let t = self.db.type_(type_id);
        let base: BTreeMap<i32, f64> = t.map(|t| t.7.clone()).unwrap_or_default();
        let it = Item {
            type_id,
            kind,
            state,
            group: t.map_or(0, |t| t.1),
            req: attr::REQ.iter().filter_map(|a| base.get(a).copied()).filter(|v| *v > 0.0).collect(),
            effects: t.map(|t| t.8.clone()).unwrap_or_default(),
            base,
            other: None,
            slot_index: None,
            count: None,
            squads: None,
            active: None,
        };
        self.items.push(it);
        self.by.push(HashMap::new());
        self.items.len() - 1
    }

    /// fleet command-burst buffs: one synthetic source per buff id, applied through the buff collection's modifier lists (CCP's aggregate
    /// rule keeps the strongest source per id)
    fn buffs(&mut self) {
        let mut best: Vec<(u32, f64)> = vec![];
        for b in &self.input.buffs {
            let Some(def) = self.db.raw.dbuff.get(&b.id) else { continue };
            if !b.value.is_finite() {
                continue;
            }
            let cur = best.iter().position(|(id, _)| *id == b.id);
            let better = match cur {
                None => true,
                Some(p) => {
                    let cv = best[p].1;
                    if def.0 == "Minimum" { b.value < cv } else { b.value.abs() > cv.abs() }
                }
            };
            if better {
                match cur {
                    Some(p) => best[p].1 = b.value,
                    None => best.push((b.id, b.value)),
                }
            }
        }
        for (id, value) in best {
            let it = self.mk(0, Kind::Fleet, 1);
            self.items[it].base.insert(-1, value);
            self.fleet.push((it, id));
        }
    }

    fn locations(&self, b: &mut Build, dom: ItemId) -> Vec<ItemId> {
        if let Some(l) = b.loc.get(&dom) {
            return l.clone();
        }
        let d = &self.items[dom];
        let l: Vec<ItemId> = match d.kind {
            Kind::Ship => (0..self.items.len()).filter(|i| matches!(self.items[*i].kind, Kind::Module | Kind::Rig | Kind::Sub | Kind::Charge)).collect(),
            Kind::Char => (0..self.items.len()).filter(|i| matches!(self.items[*i].kind, Kind::Skill | Kind::Implant)).collect(),
            Kind::Module => d.other.into_iter().collect(),
            _ => vec![],
        };
        b.loc.insert(dom, l.clone());
        l
    }

    fn owned(&self, b: &mut Build) -> Vec<ItemId> {
        b.owned
            .get_or_insert_with(|| (0..self.items.len()).filter(|i| !matches!(self.items[*i].kind, Kind::Char | Kind::Skill | Kind::Implant)).collect())
            .clone()
    }

    fn requiring(&self, b: &mut Build, key: (u8, ItemId), list: &[ItemId], skill: i64) -> Vec<ItemId> {
        let k = (key.0, key.1, skill);
        if let Some(r) = b.requiring.get(&k) {
            return r.clone();
        }
        let r: Vec<ItemId> = list.iter().copied().filter(|i| self.items[*i].req.contains(&(skill as f64))).collect();
        b.requiring.insert(k, r.clone());
        r
    }

    /// whether the effects of this category are in force for an item in this state
    fn on(it: &Item, cat: i64) -> bool {
        if it.kind == Kind::Charge && it.state < 1 {
            return false;
        }
        match cat {
            0 => true,
            4 => it.state >= 1,
            1 => it.state >= 2,
            5 => it.state >= 3,
            _ => false, // target, area and the rest don't apply to oneself
        }
    }

    fn add(&mut self, t: ItemId, attr: i32, m: Mod) {
        self.by[t].entry(attr).or_default().push(m);
    }

    fn build_fleet(&mut self, b: &mut Build) {
        for (item, id) in self.fleet.clone() {
            let def = &self.db.raw.dbuff[&id];
            let op = op_of(&def.1);
            let m = Mod { src: Src::Item(item), src_attr: -1, op, pen: penalised_op(op), direct: true, grp: None };
            let mut on_ship = self.locations(b, self.ship);
            on_ship.extend(self.drones.iter().copied());
            for a in &def.2 {
                self.add(self.ship, *a, m.clone());
            }
            for a in &def.3 {
                for t in &on_ship {
                    self.add(*t, *a, m.clone());
                }
            }
            for (a, g) in &def.4 {
                for t in &on_ship {
                    if self.items[*t].group == *g {
                        self.add(*t, *a, m.clone());
                    }
                }
            }
            for (a, sk) in &def.5 {
                for t in &on_ship {
                    if self.items[*t].req.contains(sk) {
                        self.add(*t, *a, m.clone());
                    }
                }
            }
        }
    }

    fn build_hand(&mut self, b: &mut Build) {
        let db = self.db;
        for it in 0..self.items.len() {
            let (kind, state) = (self.items[it].kind, self.items[it].state);
            if !matches!(kind, Kind::Module | Kind::Drone) || state < 2 {
                continue;
            }
            for eid in self.items[it].effects.clone() {
                let Some(rules) = db.effect(eid).and_then(|e| hand_rules(&e.0)) else { continue };
                for r in rules {
                    if r.bare && self.items[it].other.is_some() {
                        continue;
                    }
                    let (a, by) = (db.attr_id(&r.attr), db.attr_id(&r.by));
                    if a < 0 || by < 0 || !self.items[it].base.contains_key(&by) {
                        continue;
                    }
                    let direct = r.target == "ship" || r.target == "self";
                    let m = Mod { src: Src::Item(it), src_attr: by, op: r.op, pen: r.pen && penalised_op(r.op), direct, grp: r.grp };
                    if r.target == "self" {
                        self.add(it, a, m);
                    } else if r.target == "ship" {
                        self.add(self.ship, a, m);
                    } else {
                        for t in self.locations(b, self.ship) {
                            if db.group_name(self.items[t].group) == &r.target[2..] {
                                self.add(t, a, m.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    fn build(&mut self) {
        let db = self.db;
        let mut b = Build { loc: HashMap::new(), owned: None, requiring: HashMap::new() };
        self.build_fleet(&mut b);
        self.build_hand(&mut b);
        for it in 0..self.items.len() {
            for eid in self.items[it].effects.clone() {
                let Some(e) = db.effect(eid) else { continue };
                if e.7.is_empty() || !Self::on(&self.items[it], e.1) {
                    continue;
                }
                // booster side effects are opt-in
                if self.items[it].kind == Kind::Implant && is_side_effect(&e.0) && !self.input.booster_side.as_ref().is_some_and(|s| s.contains(&eid)) {
                    continue;
                }
                for [dom, func, modified, modifying, op, extra] in e.7.iter().copied() {
                    if dom == 4 {
                        continue;
                    }
                    let d = match dom {
                        0 => Some(self.ship),
                        1 => Some(self.char_),
                        2 => Some(it),
                        _ => self.items[it].other,
                    };
                    let Some(d) = d else { continue };
                    let kind = self.items[it].kind;
                    let m = Mod {
                        src: Src::Item(it),
                        src_attr: modifying as i32,
                        op: op as i32,
                        direct: func == 0,
                        grp: Some(group_of(eid, op as i32)),
                        pen: penalised_op(op as i32) && !exempt(kind),
                    };
                    let targets: Vec<ItemId> = match func {
                        0 => vec![d],
                        1 => self.locations(&mut b, d),
                        2 => self.locations(&mut b, d).into_iter().filter(|x| self.items[*x].group as i64 == extra).collect(),
                        3 => {
                            let l = self.locations(&mut b, d);
                            self.requiring(&mut b, (0, d), &l, extra)
                        }
                        _ => {
                            let o = self.owned(&mut b);
                            self.requiring(&mut b, (1, 0), &o, extra)
                        }
                    };
                    for t in targets {
                        self.add(t, modified as i32, m.clone());
                    }
                }
            }
        }
    }

    /// the modified value of an attribute; the attribute's default when the item lacks it
    pub fn get(&self, it: ItemId, attr: i32) -> f64 {
        if let Some(v) = self.memo.borrow()[it].get(&attr) {
            return *v;
        }
        let def = self.db.attr(attr);
        let dv = def.map_or(0.0, |d| d.3);
        let item = &self.items[it];
        if self.busy.borrow().contains(&(it, attr)) {
            return item.base.get(&attr).copied().unwrap_or(dv);
        }
        self.busy.borrow_mut().insert((it, attr));
        let mut v = item.base.get(&attr).copied();
        let mods = self.by[it].get(&attr);
        // an attribute the item lacks but that has a definition starts from its default when something modifies it directly
        if v.is_none()
            && let Some(ms) = mods
            && (item.kind == Kind::Char || ms.iter().any(|x| x.direct))
        {
            v = Some(dv);
        }
        let Some(mut v) = v else {
            self.busy.borrow_mut().remove(&(it, attr));
            self.memo.borrow_mut()[it].insert(attr, dv);
            return dv;
        };
        if let Some(ms) = mods {
            v = self.apply(v, ms, def);
        }
        if round2(attr) {
            v = round_half_even2(v);
        }
        self.busy.borrow_mut().remove(&(it, attr));
        self.memo.borrow_mut()[it].insert(attr, v);
        v
    }

    /// an attribute's value with extra modifiers folded into the normal chains. Used where pyfa applies a hand-coded effect after
    /// everything else (propulsion); never memoised
    pub fn get_with(&self, it: ItemId, attr: i32, extras: &[Extra]) -> f64 {
        if extras.is_empty() {
            return self.get(it, attr);
        }
        let def = self.db.attr(attr);
        let mut mods: Vec<Mod> = self.by[it].get(&attr).cloned().unwrap_or_default();
        for x in extras {
            mods.push(Mod { src: Src::Lit(x.value), src_attr: -1, op: x.op, pen: x.pen && penalised_op(x.op), direct: true, grp: x.grp });
        }
        let start = self.items[it].base.get(&attr).copied().unwrap_or_else(|| def.map_or(0.0, |d| d.3));
        let mut v = self.apply(start, &mods, def);
        if round2(attr) {
            v = round_half_even2(v);
        }
        v
    }

    fn apply(&self, v0: f64, mods: &[Mod], def: Option<&RawAttr>) -> f64 {
        let mut v = v0;
        let stackable = def.is_some_and(|d| d.1 == 1);
        let high_good = def.is_some_and(|d| d.2 == 1);
        let val = |m: &Mod| -> Option<f64> {
            match m.src {
                Src::Lit(x) => Some(x),
                Src::Item(i) => {
                    let has_base = self.items[i].base.contains_key(&m.src_attr);
                    let has_mods = self.by[i].contains_key(&m.src_attr);
                    if !has_base && !has_mods { None } else { Some(self.get(i, m.src_attr)) }
                }
            }
        };
        let mult = |op: i32, x: f64| -> f64 {
            match op {
                0 | 4 => x,
                1 | 5 => {
                    if x == 0.0 {
                        1.0
                    } else {
                        1.0 / x
                    }
                }
                _ => 1.0 + x / 100.0,
            }
        };
        // penalised multipliers, chained per pyfa penalty group; a group is applied at the step of its lowest operation, so a group that
        // only holds one operation behaves exactly like a per-operation chain
        let mut chains: Vec<(&'static str, i32, Vec<f64>)> = vec![];
        for m in mods {
            if !m.pen || stackable || !penalised_op(m.op) {
                continue;
            }
            let Some(x) = val(m) else { continue };
            let k = m.grp.unwrap_or("default");
            let p = match chains.iter().position(|c| c.0 == k) {
                Some(p) => p,
                None => {
                    chains.push((k, m.op, vec![]));
                    chains.len() - 1
                }
            };
            chains[p].1 = chains[p].1.min(m.op);
            chains[p].2.push(mult(m.op, x));
        }
        for op in [-1, 0, 1, 2, 3, 4, 5, 6, 7] {
            let vals: Vec<(f64, &Mod)> = mods.iter().filter(|m| m.op == op).filter_map(|m| val(m).map(|x| (x, m))).collect();
            if vals.is_empty() {
                continue;
            }
            match op {
                -1 | 7 => {
                    let xs = vals.iter().map(|x| x.0);
                    v = if high_good { xs.fold(f64::NEG_INFINITY, f64::max) } else { xs.fold(f64::INFINITY, f64::min) };
                }
                2 => {
                    for (x, _) in &vals {
                        v += x;
                    }
                }
                3 => {
                    for (x, _) in &vals {
                        v -= x;
                    }
                }
                _ => {
                    for (x, m) in &vals {
                        if !(m.pen && !stackable) {
                            v *= mult(op, *x);
                        }
                    }
                }
            }
            for c in chains.iter_mut() {
                if c.1 == op && !c.2.is_empty() {
                    v *= stack(&c.2);
                    c.2.clear();
                }
            }
        }
        v
    }

    /// by attribute name
    pub fn n(&self, it: ItemId, name: &str) -> f64 {
        self.get(it, self.db.attr_id(name))
    }

    pub fn item(&self, it: ItemId) -> &Item {
        &self.items[it]
    }

    pub fn has_effect(&self, it: ItemId, name: &str) -> bool {
        self.items[it].effects.iter().any(|e| self.db.effect(*e).is_some_and(|e| e.0 == name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(x: f64, op: i32, pen: bool) -> Mod {
        Mod { src: Src::Lit(x), src_attr: 0, op, pen, direct: false, grp: None }
    }

    /// the operations run in pyfa's order, and a penalised chain lands at the step of its own operation, not before: with an add and a
    /// subtract under a percentage, the percentage takes the sum of both. The expected values were worked out by hand in python.
    #[test]
    fn operations_run_in_order_and_a_chain_waits_for_its_turn() {
        let db = FitDb::get();
        let calc = Calc::new(db, &FitInput::new(587));
        let near = |a: f64, b: f64| assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} vs {b}");
        near(calc.apply(100.0, &[lit(10.0, 2, false), lit(5.0, 3, false), lit(-20.0, 6, true)], None), 84.0);
        near(calc.apply(100.0, &[lit(10.0, 2, false), lit(5.0, 3, false), lit(-20.0, 6, false)], None), 84.0);
        // two penalised: the stronger counts in full, the next at exp(-(1 / 2.67)^2)
        near(calc.apply(100.0, &[lit(-10.0, 6, true), lit(-20.0, 6, true)], None), 73.04704015359683);
        near(calc.apply(100.0, &[lit(10.0, 2, false), lit(5.0, 3, false), lit(-10.0, 6, true), lit(-20.0, 6, true)], None), 76.69939216127666);
    }

    /// eve's roundHalfEven2: a tie goes to the even hundredth, below zero as above it (the values are Node's)
    #[test]
    fn ties_round_to_the_even_hundredth_on_both_sides_of_zero() {
        for (v, want) in [(-0.135, -0.14), (-0.125, -0.12), (-0.145, -0.14), (-2.675, -2.68), (0.135, 0.14), (0.125, 0.12), (0.145, 0.14), (1.005, 1.0)] {
            assert_eq!(round_half_even2(v), want, "round_half_even2({v})");
        }
    }
}
