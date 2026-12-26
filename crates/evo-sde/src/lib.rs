//! The game data of the market desk, baked into the binary: every item type with its group and volume, the market-group tree, the regions,
//! the constellations, the systems with their security and constellation, and the NPC stations. It is read from `data/sde.tsv`, which `tools/gen-sde.mjs` makes from eve's own
//! baked files (themselves made from CCP's static-data export), so evevoid and eve.xcy.cx never disagree about what an item is called.
//!
//! `map` holds where each system lies and which stargates join them, read from `data/map.tsv` in the order eve lists them (the route
//! planner's tie rule depends on that order).
//!
//! Names borrow from the embedded text: nothing is copied, and the one parse at first use takes a few milliseconds.
//!
//! `search` and `resolve` are eve's `type-search.ts` ported with its quirks (prefix before substring, separate quotas, the cut at two
//! UTF-16 units, JavaScript's idea of white space); `tests/oracle.rs` replays what eve's own code answered.

pub mod hubs;
pub mod industry;
pub mod map;

use std::collections::HashMap;
use std::sync::OnceLock;

static TEXT: &str = include_str!("../data/sde.tsv");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub id: u32,
    pub name: &'static str,
    pub group: u32,
    /// 0 for an item that is not sold on the market
    pub market_group: u32,
    pub volume: Option<f64>,
}

impl Type {
    pub fn marketable(&self) -> bool {
        self.market_group != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketGroup {
    pub id: u32,
    pub name: &'static str,
    /// 0 for a root
    pub parent: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub id: u32,
    pub name: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Constellation {
    pub id: u32,
    pub name: &'static str,
    pub region: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct System {
    pub id: u32,
    pub name: &'static str,
    pub region: u32,
    pub constellation: u32,
    pub security: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Station {
    pub id: u32,
    pub name: &'static str,
    pub system: u32,
    pub region: u32,
}

pub struct Sde {
    types: Vec<Type>,
    type_at: HashMap<u32, u32>,
    groups: HashMap<u32, MarketGroup>,
    regions: Vec<Region>,
    constellations: HashMap<u32, Constellation>,
    systems: HashMap<u32, System>,
    stations: HashMap<u32, Station>,
    /// the build of CCP's export this was made from
    pub build: &'static str,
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

fn opt_f64(s: &str, what: &str, line: usize) -> Result<Option<f64>, ParseError> {
    if s.is_empty() { Ok(None) } else { num(s, what, line).map(Some) }
}

impl Sde {
    /// the data of this build, parsed once
    pub fn get() -> &'static Sde {
        static SDE: OnceLock<Sde> = OnceLock::new();
        SDE.get_or_init(|| Sde::parse(TEXT).expect("the embedded game data is checked by the tests of evo-sde"))
    }

    pub fn parse(text: &'static str) -> Result<Sde, ParseError> {
        let mut sde = Sde {
            types: Vec::new(),
            type_at: HashMap::new(),
            groups: HashMap::new(),
            regions: Vec::new(),
            constellations: HashMap::new(),
            systems: HashMap::new(),
            stations: HashMap::new(),
            build: "",
        };
        #[derive(Clone, Copy, PartialEq)]
        enum Sec {
            None,
            Types,
            Groups,
            Regions,
            Constellations,
            Systems,
            Stations,
        }
        let mut sec = Sec::None;
        for (n, line) in text.lines().enumerate() {
            let n = n + 1;
            if let Some(head) = line.strip_prefix('#') {
                if head.starts_with(" evevoid game data v1") {
                    // "... (CCP static-data export, build 3646012, 2026-10-23T11:09:07Z)"
                    sde.build = head.split("build ").nth(1).and_then(|r| r.split([',', ')']).next()).unwrap_or("");
                    continue;
                }
                sec = match head.split('\t').next().unwrap_or("") {
                    "types" => Sec::Types,
                    "market groups" => Sec::Groups,
                    "regions" => Sec::Regions,
                    "constellations" => Sec::Constellations,
                    "systems" => Sec::Systems,
                    "stations" => Sec::Stations,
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
                Sec::Types => 5,
                Sec::Groups => 3,
                Sec::Regions => 2,
                Sec::Constellations => 3,
                Sec::Systems => 5,
                Sec::Stations => 4,
            };
            if f.len() != need {
                return Err(ParseError(format!("line {n}: {} fields, wanted {need}", f.len())));
            }
            match sec {
                Sec::Types => {
                    let t = Type {
                        id: num(f[0], "type id", n)?,
                        name: f[1],
                        group: num(f[2], "group", n)?,
                        market_group: num(f[3], "market group", n)?,
                        volume: opt_f64(f[4], "volume", n)?,
                    };
                    sde.type_at.insert(t.id, sde.types.len() as u32);
                    sde.types.push(t);
                }
                Sec::Groups => {
                    let g = MarketGroup { id: num(f[0], "market group id", n)?, name: f[1], parent: num(f[2], "parent", n)? };
                    sde.groups.insert(g.id, g);
                }
                Sec::Regions => sde.regions.push(Region { id: num(f[0], "region id", n)?, name: f[1] }),
                Sec::Constellations => {
                    let c = Constellation { id: num(f[0], "constellation id", n)?, name: f[1], region: num(f[2], "region", n)? };
                    sde.constellations.insert(c.id, c);
                }
                Sec::Systems => {
                    let s = System {
                        id: num(f[0], "system id", n)?,
                        name: f[1],
                        region: num(f[2], "region", n)?,
                        constellation: num(f[3], "constellation", n)?,
                        security: opt_f64(f[4], "security", n)?,
                    };
                    sde.systems.insert(s.id, s);
                }
                Sec::Stations => {
                    let s = Station { id: num(f[0], "station id", n)?, name: f[1], system: num(f[2], "system", n)?, region: num(f[3], "region", n)? };
                    sde.stations.insert(s.id, s);
                }
                Sec::None => {}
            }
        }
        if sde.types.is_empty() || sde.regions.is_empty() {
            return Err(ParseError("no types or no regions".into()));
        }
        Ok(sde)
    }

    /// every type, in the order of eve's own list (which the search walks)
    pub fn types(&self) -> &[Type] {
        &self.types
    }

    pub fn ty(&self, id: u32) -> Option<&Type> {
        self.type_at.get(&id).map(|&i| &self.types[i as usize])
    }

    pub fn market_group(&self, id: u32) -> Option<&MarketGroup> {
        self.groups.get(&id)
    }

    /// the names from the root of the market tree down to this group, e.g. `Manufacture & Research > Materials > Minerals`
    pub fn group_path(&self, id: u32) -> Vec<&'static str> {
        let mut path = Vec::new();
        let mut at = id;
        // a loop in the data would never end: the tree is at most a few dozen deep
        for _ in 0..64 {
            let Some(g) = self.groups.get(&at) else { break };
            path.push(g.name);
            if g.parent == 0 {
                break;
            }
            at = g.parent;
        }
        path.reverse();
        path
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    pub fn region(&self, id: u32) -> Option<&Region> {
        self.regions.iter().find(|r| r.id == id)
    }

    pub fn constellation(&self, id: u32) -> Option<&Constellation> {
        self.constellations.get(&id)
    }

    pub fn constellation_count(&self) -> usize {
        self.constellations.len()
    }

    pub fn system(&self, id: u32) -> Option<&System> {
        self.systems.get(&id)
    }

    /// a solar system by what was typed: the name itself in any case, else the shortest name that starts with it (the lower id on a tie).
    /// Two letters at least, as a search by name is.
    pub fn find_system(&self, q: &str) -> Option<&System> {
        let q = js_trim(q).to_uppercase();
        if q.encode_utf16().count() < 2 {
            return None;
        }
        let mut best: Option<&System> = None;
        for s in self.systems.values() {
            let n = s.name.to_uppercase();
            if n == q {
                return Some(s);
            }
            if n.starts_with(&q) && best.is_none_or(|b| (s.name.len(), s.id) < (b.name.len(), b.id)) {
                best = Some(s);
            }
        }
        best
    }

    pub fn station(&self, id: u32) -> Option<&Station> {
        self.stations.get(&id)
    }

    pub fn counts(&self) -> [usize; 5] {
        [self.types.len(), self.groups.len(), self.regions.len(), self.systems.len(), self.stations.len()]
    }

    /// Eve's `searchTypes`: names that start with the query first, then names that contain it, at most `limit` in all. The two kinds have
    /// separate quotas (`limit` and three times that), so a common stem cannot crowd out the real prefix matches.
    pub fn search(&self, q: &str, limit: usize) -> Vec<&Type> {
        let q = js_trim(q);
        if q.encode_utf16().count() < 2 {
            return Vec::new();
        }
        let s = q.to_uppercase();
        let (mut starts, mut has): (Vec<&Type>, Vec<&Type>) = (Vec::new(), Vec::new());
        for t in &self.types {
            if starts.len() >= limit && has.len() >= limit * 3 {
                break;
            }
            let n = t.name.to_uppercase();
            if n.starts_with(&s) {
                if starts.len() < limit {
                    starts.push(t);
                }
            } else if n.contains(&s) && has.len() < limit * 3 {
                has.push(t);
            }
        }
        starts.extend(has);
        starts.truncate(limit);
        starts
    }

    /// Eve's `resolveType`: the exact name, else the top of the suggestions
    pub fn resolve(&self, q: &str) -> Option<&Type> {
        let s = js_trim(q).to_uppercase();
        if s.is_empty() {
            return None;
        }
        self.types.iter().find(|t| t.name.to_uppercase() == s).or_else(|| self.search(q, 1).into_iter().next())
    }
}

/// JavaScript's `String.prototype.trim`: its white space is not Rust's (it has the byte-order mark and lacks U+0085)
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> Sde {
        let text = "#types\tid\tname\tgroup\tmarket group\tvolume\n\t1\t😀 Smile\t1\t1\t0.5\n\t2\tTritanium\t1\t1\t\n#regions\tid\tname\n\t10\tR\n";
        Sde::parse(Box::leak(text.to_string().into_boxed_str())).unwrap()
    }

    #[test]
    fn a_system_is_found_by_its_name_or_by_how_it_starts() {
        let sde = Sde::get();
        let id = |q: &str| sde.find_system(q).map(|s| s.id);
        assert_eq!(id("Jita"), Some(30000142));
        assert_eq!(id("  jita "), Some(30000142), "any case, trimmed");
        assert_eq!(id("jit"), Some(30000142), "the start of a name");
        assert_eq!(id("Amarr"), Some(30002187));
        assert_eq!(id("j"), None, "one letter is too few");
        assert_eq!(id("Zzzqx"), None);
        assert_eq!(id(""), None);
    }

    #[test]
    fn the_cut_at_two_characters_counts_utf16_units_like_javascript() {
        let s = tiny();
        // one character, but two UTF-16 units, so eve searches it
        assert_eq!(s.search("😀", 5).iter().map(|t| t.id).collect::<Vec<_>>(), [1]);
        // one unit is too short, in both
        assert!(s.search("T", 5).is_empty());
        assert_eq!(s.search("TR", 5).len(), 1);
    }

    #[test]
    fn trimming_is_javascripts() {
        let s = tiny();
        // the byte-order mark and the no-break space are trimmed there; U+0085 is not
        assert_eq!(s.resolve("\u{feff}Tritanium").map(|t| t.id), Some(2));
        assert_eq!(s.resolve("\u{a0}tritanium\u{2003}").map(|t| t.id), Some(2));
        assert_eq!(s.resolve("\u{85}tritanium"), None);
    }

    #[test]
    fn a_volume_may_be_missing_and_a_type_may_not_be_for_sale() {
        let s = tiny();
        assert_eq!(s.ty(2).unwrap().volume, None);
        assert_eq!(s.ty(1).unwrap().volume, Some(0.5));
    }
}
