//! The industry data of the IND desk: the blueprints that build or react something (what a run takes, what it makes, how long it runs), the
//! structure rigs and which products each kind of rig reaches. Read from `data/industry.tsv`, which `tools/gen-industry.mjs` makes from
//! eve's own baked files; `tests/industry.rs` replays what eve's own code answered about it.
//!
//! The rule that matters: a product belongs to the first blueprint, in the order of eve's file, that builds or reacts it
//! (`features/industry/index.tsx`, `prodToBp`). Everything else here is a lookup.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

static TEXT: &str = include_str!("../data/industry.tsv");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Activity {
    Manufacturing,
    Reaction,
}

impl Activity {
    pub fn id(self) -> &'static str {
        match self {
            Activity::Manufacturing => "manufacturing",
            Activity::Reaction => "reaction",
        }
    }

    fn parse(s: &str) -> Option<Activity> {
        match s {
            "manufacturing" => Some(Activity::Manufacturing),
            "reaction" => Some(Activity::Reaction),
            _ => None,
        }
    }
}

/// a type and how many of it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub type_id: u32,
    pub quantity: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Blueprint {
    pub id: u32,
    /// the most runs one job may have (the blueprint's max production limit)
    pub max_runs: u32,
    /// seconds a manufacturing run takes at ME 0 and TE 0 (a reaction's own is `reaction_seconds`)
    pub manufacturing_seconds: u32,
    pub reaction_seconds: u32,
    materials: Vec<(Activity, Line)>,
    products: Vec<(Activity, Line)>,
}

impl Blueprint {
    /// what one run of `activity` takes, in the order of eve's file
    pub fn materials(&self, activity: Activity) -> impl Iterator<Item = Line> + '_ {
        self.materials.iter().filter(move |(a, _)| *a == activity).map(|(_, l)| *l)
    }

    /// what one run of `activity` makes (the first line, which is the only one there is)
    pub fn product(&self, activity: Activity) -> Option<Line> {
        self.products.iter().find(|(a, _)| *a == activity).map(|(_, l)| *l)
    }

    /// the seconds of one run at ME 0 and TE 0: a reaction's own, or the manufacturing time when it has none
    /// (`isRxn ? bp.rt || bp.mt : bp.mt`)
    pub fn base_seconds(&self, activity: Activity) -> u32 {
        match activity {
            Activity::Manufacturing => self.manufacturing_seconds,
            Activity::Reaction if self.reaction_seconds != 0 => self.reaction_seconds,
            Activity::Reaction => self.manufacturing_seconds,
        }
    }
}

/// who makes a product: the blueprint, the activity, and how many a run yields (at least one)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Owner<'a> {
    pub blueprint: &'a Blueprint,
    pub activity: Activity,
    pub per_run: u32,
}

/// a structure rig. `set` is the size of structure it fits ("M", "L", "XL") and `category` what it bonuses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    pub type_id: u32,
    pub name: &'static str,
    pub set: &'static str,
    pub category: &'static str,
    /// percent off the materials, before the security multiplier
    pub material_bonus: f64,
    /// percent off the time, before the security multiplier
    pub time_bonus: f64,
}

pub struct Industry {
    blueprints: Vec<Blueprint>,
    at: HashMap<u32, usize>,
    owner: HashMap<u32, (usize, Activity, u32)>,
    rigs: Vec<Rig>,
    rig_groups: HashMap<u32, HashSet<u32>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn num<T: std::str::FromStr>(s: &str, what: &str, line: usize) -> Result<T, ParseError> {
    s.parse().map_err(|_| ParseError(format!("line {line}: {what} is not a number: {s:?}")))
}

fn activity(s: &str, line: usize) -> Result<Activity, ParseError> {
    Activity::parse(s).ok_or_else(|| ParseError(format!("line {line}: an activity called {s:?}")))
}

impl Industry {
    /// the data of this build, parsed once
    pub fn get() -> &'static Industry {
        static DATA: OnceLock<Industry> = OnceLock::new();
        DATA.get_or_init(|| Industry::parse(TEXT).expect("the embedded industry data is checked by the tests of evo-sde"))
    }

    pub fn parse(text: &'static str) -> Result<Industry, ParseError> {
        let mut d = Industry { blueprints: Vec::new(), at: HashMap::new(), owner: HashMap::new(), rigs: Vec::new(), rig_groups: HashMap::new() };
        #[derive(Clone, Copy, PartialEq)]
        enum Sec {
            None,
            Blueprints,
            Materials,
            Products,
            Rigs,
            RigGroups,
        }
        let mut sec = Sec::None;
        for (n, line) in text.lines().enumerate() {
            let n = n + 1;
            if let Some(head) = line.strip_prefix('#') {
                if head.starts_with(" evevoid industry data v1") {
                    continue;
                }
                sec = match head.split('\t').next().unwrap_or("") {
                    "blueprints" => Sec::Blueprints,
                    "materials" => Sec::Materials,
                    "products" => Sec::Products,
                    "rigs" => Sec::Rigs,
                    "rig groups" => Sec::RigGroups,
                    other => return Err(ParseError(format!("line {n}: a section called {other:?}"))),
                };
                continue;
            }
            let Some(row) = line.strip_prefix('\t') else {
                if line.is_empty() {
                    continue;
                }
                return Err(ParseError(format!("line {n}: a row that does not start with a tab")));
            };
            let f: Vec<&'static str> = row.split('\t').collect();
            let need = match sec {
                Sec::None => return Err(ParseError(format!("line {n}: a row before any section"))),
                Sec::Blueprints => 4,
                Sec::Materials | Sec::Products => 4,
                Sec::Rigs => 6,
                Sec::RigGroups => 2,
            };
            if f.len() != need {
                return Err(ParseError(format!("line {n}: {} fields, wanted {need}", f.len())));
            }
            match sec {
                Sec::Blueprints => {
                    let b = Blueprint {
                        id: num(f[0], "blueprint id", n)?,
                        max_runs: num(f[1], "max runs", n)?,
                        manufacturing_seconds: num(f[2], "manufacturing seconds", n)?,
                        reaction_seconds: num(f[3], "reaction seconds", n)?,
                        materials: Vec::new(),
                        products: Vec::new(),
                    };
                    d.at.insert(b.id, d.blueprints.len());
                    d.blueprints.push(b);
                }
                Sec::Materials | Sec::Products => {
                    let id: u32 = num(f[0], "blueprint id", n)?;
                    let Some(&i) = d.at.get(&id) else {
                        return Err(ParseError(format!("line {n}: a line of blueprint {id}, which was not declared")));
                    };
                    let a = activity(f[1], n)?;
                    let l = Line { type_id: num(f[2], "type id", n)?, quantity: num(f[3], "quantity", n)? };
                    if sec == Sec::Materials {
                        d.blueprints[i].materials.push((a, l));
                    } else {
                        d.blueprints[i].products.push((a, l));
                        // the first blueprint, in file order, to make a product owns it; a run yields at least one (`qty || 1`)
                        d.owner.entry(l.type_id).or_insert((i, a, l.quantity.max(1)));
                    }
                }
                Sec::Rigs => d.rigs.push(Rig {
                    type_id: num(f[0], "rig type", n)?,
                    name: f[1],
                    set: f[2],
                    category: f[3],
                    material_bonus: num(f[4], "material bonus", n)?,
                    time_bonus: num(f[5], "time bonus", n)?,
                }),
                Sec::RigGroups => {
                    let g: u32 = num(f[0], "rig group", n)?;
                    let set = f[1].split(',').map(|p| num(p, "product group", n)).collect::<Result<HashSet<u32>, _>>()?;
                    d.rig_groups.insert(g, set);
                }
                Sec::None => {}
            }
        }
        if d.blueprints.is_empty() || d.rigs.is_empty() {
            return Err(ParseError("no blueprints or no rigs".into()));
        }
        Ok(d)
    }

    pub fn blueprints(&self) -> &[Blueprint] {
        &self.blueprints
    }

    pub fn blueprint(&self, id: u32) -> Option<&Blueprint> {
        self.at.get(&id).map(|&i| &self.blueprints[i])
    }

    /// who builds or reacts `product`, when anyone does
    pub fn owner_of(&self, product: u32) -> Option<Owner<'_>> {
        self.owner.get(&product).map(|&(i, activity, per_run)| Owner { blueprint: &self.blueprints[i], activity, per_run })
    }

    pub fn rigs(&self) -> &[Rig] {
        &self.rigs
    }

    pub fn rig(&self, type_id: u32) -> Option<&Rig> {
        self.rigs.iter().find(|r| r.type_id == type_id)
    }

    /// the rigs that fit a structure of size `set` and bonus `category` ("manufacturing" or "reaction"), the page's `rigOpts`
    pub fn rigs_for(&self, set: &str, category: &str) -> impl Iterator<Item = &Rig> + '_ {
        let (set, category) = (set.to_string(), category.to_string());
        self.rigs.iter().filter(move |r| r.set == set && r.category == category)
    }

    /// does a rig of this item group bonus products of that item group? `false` is the safe underestimate, as on the web.
    pub fn rig_reaches(&self, rig_group: u32, product_group: u32) -> bool {
        self.rig_groups.get(&rig_group).is_some_and(|s| s.contains(&product_group))
    }

    /// every rig group and the product groups it reaches, sorted (for the tests)
    pub fn rig_groups(&self) -> Vec<(u32, Vec<u32>)> {
        let mut v: Vec<(u32, Vec<u32>)> = self
            .rig_groups
            .iter()
            .map(|(g, s)| {
                let mut s: Vec<u32> = s.iter().copied().collect();
                s.sort_unstable();
                (*g, s)
            })
            .collect();
        v.sort_unstable();
        v
    }
}
