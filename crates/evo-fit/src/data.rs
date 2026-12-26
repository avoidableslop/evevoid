//! The dogma data, baked from eve's own export (`public/data/fit.json`, without the hull-bonus texts): the attributes, the effects and the
//! modifiers they carry, the groups, and every type a fit can hold (hulls, modules, charges, drones, fighters, skills, implants), with the
//! attribute values each type is born with. Typed accessors over it are `FitDb`, eve's `FitDB`.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// `[name, stackable, highIsGood, default, unit]`
#[derive(Deserialize, Debug)]
pub struct RawAttr(pub String, pub u8, pub u8, pub f64, pub i64);

/// `[domain, func, modifiedAttr, modifyingAttr, operation, groupOrSkill]`
pub type RawMod = [i64; 6];

/// `[name, category, durationAttr, dischargeAttr, rangeAttr, falloffAttr, trackingAttr, mods]`
#[derive(Deserialize, Debug)]
pub struct RawEffect(pub String, pub i64, pub i64, pub i64, pub i64, pub i64, pub i64, pub Vec<RawMod>);

/// `[name, group, category, metaGroup, marketGroup, techLevel, metaLevel, attrs, effectIds]`
#[derive(Deserialize, Debug)]
pub struct RawType(pub String, pub u32, pub u32, pub u32, pub u32, pub u32, pub f64, pub BTreeMap<i32, f64>, pub Vec<u32>);

/// a command-burst buff: `[aggregate, operation, itemAttrs, locationAttrs, [attr, group][], [attr, skill][]]`
#[derive(Deserialize, Debug)]
pub struct RawDbuff(pub String, pub String, pub Vec<i32>, pub Vec<i32>, pub Vec<(i32, u32)>, pub Vec<(i32, f64)>);

/// an abyssal mutaplasmid: the range each attribute may roll in, and what each base type turns into
#[derive(Deserialize, Debug)]
pub struct RawMuta {
    pub a: BTreeMap<i32, (f64, f64)>,
    pub i: Vec<(Vec<u32>, u32)>,
}

#[derive(Deserialize, Debug)]
pub struct RawFitData {
    #[serde(default)]
    pub dbuff: HashMap<u32, RawDbuff>,
    #[serde(default)]
    pub muta: HashMap<u32, RawMuta>,
    pub attrs: HashMap<i32, RawAttr>,
    pub effects: HashMap<u32, RawEffect>,
    pub groups: HashMap<u32, (String, u32)>,
    /// ascending by id, which is the order JavaScript walks an object with whole-number keys in
    pub types: BTreeMap<u32, RawType>,
}

/// where an item sits in a fit
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Slot {
    High,
    Mid,
    Low,
    Rig,
    Sub,
}

impl Slot {
    pub fn word(self) -> &'static str {
        match self {
            Slot::High => "high",
            Slot::Mid => "mid",
            Slot::Low => "low",
            Slot::Rig => "rig",
            Slot::Sub => "sub",
        }
    }
}

pub struct FitDb {
    pub raw: RawFitData,
    attr_ids: HashMap<String, i32>,
    skill_ids: Vec<u32>,
    name_idx: HashMap<String, u32>,
    slots: HashMap<u32, Slot>,
    charges_by_group: HashMap<u32, Vec<u32>>,
}

static DB: OnceLock<FitDb> = OnceLock::new();

impl FitDb {
    /// the data baked into the program, read once
    pub fn get() -> &'static FitDb {
        DB.get_or_init(|| FitDb::new(serde_json::from_str(include_str!("../data/fit.json")).expect("the baked fit data reads")))
    }

    pub fn new(raw: RawFitData) -> FitDb {
        let attr_ids = raw.attrs.iter().map(|(id, a)| (a.0.clone(), *id)).collect();
        // every skill that carries modifiers: the engine instantiates them all
        let skill_ids = raw.types.iter().filter(|(_, t)| t.2 == 16 && !t.8.is_empty()).map(|(id, _)| *id).collect();
        // case-insensitive name to type id, the first one winning
        let mut name_idx = HashMap::new();
        for (id, t) in &raw.types {
            name_idx.entry(t.0.to_lowercase()).or_insert(*id);
        }
        // the slot class comes from the marker effects (hiPower ... subSystem), the last one found winning
        let mut slots = HashMap::new();
        for (id, t) in &raw.types {
            let mut s = None;
            for e in &t.8 {
                s = match raw.effects.get(e).map(|e| e.0.as_str()) {
                    Some("hiPower") => Some(Slot::High),
                    Some("medPower") => Some(Slot::Mid),
                    Some("loPower") => Some(Slot::Low),
                    Some("rigSlot") => Some(Slot::Rig),
                    Some("subSystem") => Some(Slot::Sub),
                    _ => s,
                };
            }
            if let Some(s) = s {
                slots.insert(*id, s);
            }
        }
        let mut charges_by_group: HashMap<u32, Vec<u32>> = HashMap::new();
        for (id, t) in &raw.types {
            if t.2 == 8 {
                charges_by_group.entry(t.1).or_default().push(*id);
            }
        }
        FitDb { raw, attr_ids, skill_ids, name_idx, slots, charges_by_group }
    }

    pub fn type_(&self, id: u32) -> Option<&RawType> {
        self.raw.types.get(&id)
    }
    pub fn name(&self, id: u32) -> String {
        self.raw.types.get(&id).map_or_else(|| format!("type {id}"), |t| t.0.clone())
    }
    pub fn effect(&self, id: u32) -> Option<&RawEffect> {
        self.raw.effects.get(&id)
    }
    pub fn attr(&self, id: i32) -> Option<&RawAttr> {
        self.raw.attrs.get(&id)
    }
    pub fn attr_name(&self, id: i32) -> String {
        self.raw.attrs.get(&id).map_or_else(|| format!("attr {id}"), |a| a.0.clone())
    }
    /// -1 when no attribute has the name
    pub fn attr_id(&self, name: &str) -> i32 {
        self.attr_ids.get(name).copied().unwrap_or(-1)
    }
    pub fn group_name(&self, id: u32) -> &str {
        self.raw.groups.get(&id).map_or("", |g| g.0.as_str())
    }
    pub fn skill_ids(&self) -> &[u32] {
        &self.skill_ids
    }
    /// case-insensitive name to type id, the first one winning
    pub fn by_name(&self, name: &str) -> Option<u32> {
        self.name_idx.get(&evo_intel::js::trim(name).to_lowercase()).copied()
    }
    pub fn slot_of(&self, id: u32) -> Option<Slot> {
        self.slots.get(&id).copied()
    }
    pub fn has_effect(&self, id: u32, name: &str) -> bool {
        self.raw.types.get(&id).is_some_and(|t| t.8.iter().any(|e| self.raw.effects.get(e).is_some_and(|e| e.0 == name)))
    }
    fn category(&self, id: u32) -> Option<u32> {
        self.raw.types.get(&id).map(|t| t.2)
    }
    pub fn is_ship(&self, id: u32) -> bool {
        self.category(id) == Some(6)
    }
    pub fn is_charge(&self, id: u32) -> bool {
        self.category(id) == Some(8)
    }
    pub fn is_drone(&self, id: u32) -> bool {
        matches!(self.category(id), Some(18 | 87))
    }
    pub fn is_fighter(&self, id: u32) -> bool {
        self.category(id) == Some(87)
    }
    pub fn is_implant(&self, id: u32) -> bool {
        self.category(id) == Some(20)
    }
    pub fn muta_result(&self, muta: u32, base: u32) -> Option<u32> {
        self.raw.muta.get(&muta)?.i.iter().find(|(ap, _)| ap.contains(&base)).map(|(_, r)| *r)
    }

    /// the charges a module can load: those of its charge groups (`chargeGroup1`..`5`) that are of its size and fit its magazine, the
    /// least meta level first (eve sorts the rest of a tie by locale, which a port cannot promise; here it is by name, case aside)
    pub fn charges_for(&self, module: u32) -> Vec<u32> {
        let Some(t) = self.type_(module) else { return vec![] };
        let mut gids = vec![];
        for i in 1..=5 {
            let id = self.attr_id(&format!("chargeGroup{i}"));
            if let Some(v) = t.7.get(&id).filter(|v| **v != 0.0) {
                gids.push(*v as u32);
            }
        }
        let size = t.7.get(&128).copied();
        let cap = t.7.get(&38).copied();
        let mut out = vec![];
        for g in gids {
            for c in self.charges_by_group.get(&g).into_iter().flatten() {
                let ct = self.type_(*c);
                let cs = ct.and_then(|t| t.7.get(&128)).copied();
                let vol = ct.and_then(|t| t.7.get(&161)).copied();
                if let Some(size) = size.filter(|s| *s > 0.0)
                    && cs != Some(size)
                {
                    continue;
                }
                if let (Some(cap), Some(vol)) = (cap, vol)
                    && vol > cap + 1e-9
                {
                    continue;
                }
                out.push(*c);
            }
        }
        out.sort_by(|a, b| {
            let (ma, mb) = (self.type_(*a).map_or(0.0, |t| t.6), self.type_(*b).map_or(0.0, |t| t.6));
            ma.partial_cmp(&mb).unwrap_or(std::cmp::Ordering::Equal).then_with(|| self.name(*a).to_lowercase().cmp(&self.name(*b).to_lowercase()))
        });
        out
    }
}
