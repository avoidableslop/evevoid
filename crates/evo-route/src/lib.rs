//! The route engine of eve.xcy.cx (`src/lib/eve/route-graph.ts` and `jump.ts`) in Rust, with the same answers: the gate path between two
//! systems, as few jumps as there are or the one that keeps out of low and null security unless leaving it saves a good deal, and the
//! chain of cyno jumps a capital makes with the fuel and the fatigue it costs.
//!
//! It is pure: no window, no file, no network. A [`Galaxy`] is the systems in the order eve lists them and the stargates between them;
//! the baked one is [`Galaxy::baked`]. `tests/parity.rs` replays what eve's own code answered on the real map and on thousands of small
//! made-up ones, to the last bit: the order of the lists is part of the answer, as the first of two equal routes is the one that wins.

pub mod gate;
mod js;
pub mod jump;

use std::collections::HashMap;

use evo_sde::Sde;
use evo_sde::map::Map;

/// the three classes of space, by true security: high from 0.45 (it shows as 0.5), low above zero, null at zero and under
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    High,
    Low,
    Null,
}

/// `secBand` of eve's `format.ts`
pub fn band(sec: f64) -> Band {
    if sec >= 0.45 {
        Band::High
    } else if sec > 0.0 {
        Band::Low
    } else {
        Band::Null
    }
}

/// one solar system as the planner knows it
#[derive(Clone, Debug, PartialEq)]
pub struct Sys {
    pub id: u32,
    pub name: String,
    /// the region's id
    pub region: u32,
    /// the true security, which can be under zero
    pub sec: f64,
    /// light-years from the middle of the map
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// the systems and the stargates between them
pub struct Galaxy {
    systems: Vec<Sys>,
    at: HashMap<u32, usize>,
    /// the names in capitals, in the order they were first listed, each with the system it names
    names: Vec<(String, usize)>,
    named: HashMap<String, usize>,
    /// each system's neighbours, in the order the gates were listed
    adj: HashMap<u32, Vec<u32>>,
}

impl Galaxy {
    /// from the systems in eve's order and the stargate pairs in eve's order (each pair is one gate, and leads both ways)
    pub fn new(systems: Vec<Sys>, jumps: &[(u32, u32)]) -> Galaxy {
        let mut at = HashMap::new();
        let mut names: Vec<(String, usize)> = Vec::new();
        let mut named: HashMap<String, usize> = HashMap::new();
        for (i, s) in systems.iter().enumerate() {
            at.insert(s.id, i);
            // a name listed twice keeps its first place and names the later system, as a JavaScript `Map` does
            let up = js::upper(&s.name);
            match named.get(&up) {
                Some(&p) => names[p].1 = i,
                None => {
                    named.insert(up.clone(), names.len());
                    names.push((up, i));
                }
            }
        }
        let mut adj: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut add = |a: u32, b: u32| {
            let l = adj.entry(a).or_default();
            if !l.contains(&b) {
                l.push(b);
            }
        };
        for &(a, b) in jumps {
            add(a, b);
            add(b, a);
        }
        Galaxy { systems, at, names, named, adj }
    }

    /// the map baked into the binary: the game data's systems placed where the map has them
    pub fn baked() -> &'static Galaxy {
        static G: std::sync::OnceLock<Galaxy> = std::sync::OnceLock::new();
        G.get_or_init(|| {
            let sde = Sde::get();
            let map = Map::get();
            let systems = map
                .places()
                .iter()
                .filter_map(|p| {
                    let s = sde.system(p.id)?;
                    Some(Sys { id: p.id, name: s.name.to_string(), region: s.region, sec: s.security.unwrap_or(0.0), x: p.x, y: p.y, z: p.z })
                })
                .collect();
            Galaxy::new(systems, map.jumps())
        })
    }

    pub fn systems(&self) -> &[Sys] {
        &self.systems
    }

    pub fn system(&self, i: usize) -> &Sys {
        &self.systems[i]
    }

    /// the place of a system in the list, by its id
    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.at.get(&id).copied()
    }

    /// the systems a stargate leads to from this one
    pub fn neighbours(&self, id: u32) -> &[u32] {
        self.adj.get(&id).map_or(&[], Vec::as_slice)
    }

    /// the systems whose names start with what was typed, in the order of the list, at most `limit` of them: what to offer when the start of
    /// a name means more than one system. (eve's page offers nothing; this is not part of what the oracle replays.)
    pub fn starting(&self, q: &str, limit: usize) -> Vec<usize> {
        let up = js::upper(evo_intel::js::trim(q));
        if up.is_empty() {
            return Vec::new();
        }
        self.names.iter().filter(|(name, _)| name.starts_with(&up)).map(|(_, i)| *i).take(limit).collect()
    }

    /// the system a person means by what they typed: an id, a name in any case, or the start of a name when it is the start of one name
    /// only (so `J` means nothing and `Jit` means Jita). Surrounding white space does not count.
    pub fn resolve(&self, q: &str) -> Option<usize> {
        let n = evo_intel::js::trim(q);
        if n.is_empty() {
            return None;
        }
        if n.bytes().all(|b| b.is_ascii_digit()) {
            // an id longer than any number a system has names none
            return n.parse::<u64>().ok().and_then(|id| u32::try_from(id).ok()).and_then(|id| self.index_of(id));
        }
        let up = js::upper(n);
        if let Some(&p) = self.named.get(&up) {
            return Some(self.names[p].1);
        }
        let mut hit: Option<usize> = None;
        for (name, i) in &self.names {
            if !name.starts_with(&up) {
                continue;
            }
            if hit.is_some_and(|h| self.systems[h].id != self.systems[*i].id) {
                return None;
            }
            hit = Some(*i);
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn sys(id: u32, name: &str, sec: f64) -> Sys {
        Sys { id, name: name.into(), region: 10000002, sec, x: f64::from(id), y: 0.0, z: 0.0 }
    }

    #[test]
    fn the_bands_split_at_the_edges_the_game_draws() {
        assert_eq!(
            [1.0, 0.45, 0.449_999, 0.05, 1e-9, 0.0, -0.4, f64::NAN].map(band),
            [Band::High, Band::High, Band::Low, Band::Low, Band::Low, Band::Null, Band::Null, Band::Null]
        );
    }

    #[test]
    fn a_name_is_an_id_a_name_or_the_start_of_one_name() {
        let g = Galaxy::new(vec![sys(1, "Jita", 0.9), sys(2, "Jite", 0.5), sys(3, "Amarr", 1.0), sys(4, "Amamake", 0.4)], &[]);
        let id = |q: &str| g.resolve(q).map(|i| g.system(i).id);
        assert_eq!(id("jita"), Some(1));
        assert_eq!(id("  JITA\u{feff}"), Some(1), "white space is JavaScript's");
        assert_eq!(id("3"), Some(3), "an id");
        assert_eq!(id("0003"), Some(3), "an id with zeros in front");
        assert_eq!(id("99999999999999999999999"), None, "an id that is no system's and does not fit a number either");
        assert_eq!(id("4294967299"), None, "an id that wraps in 32 bits is not the system 3");
        assert_eq!(id("J"), None, "two names start with it");
        assert_eq!(id("Jit"), None);
        assert_eq!(id("Amar"), Some(3));
        assert_eq!(id("Ama"), None);
        assert_eq!(id(""), None);
        assert_eq!(id("   "), None);
        assert_eq!(id("Nowhere"), None);
        assert_eq!(id("Jita "), Some(1));
    }

    #[test]
    fn the_names_that_start_with_what_was_typed_come_in_the_order_of_the_list() {
        let g = Galaxy::new(vec![sys(1, "Jita", 0.9), sys(2, "Amarr", 1.0), sys(3, "Jite", 0.5), sys(4, "Jakri", 0.4)], &[]);
        let names = |q: &str, n: usize| g.starting(q, n).into_iter().map(|i| g.system(i).name.clone()).collect::<Vec<_>>();
        assert_eq!(names("j", 9), ["Jita", "Jite", "Jakri"]);
        assert_eq!(names(" JI ", 9), ["Jita", "Jite"]);
        assert_eq!(names("j", 2), ["Jita", "Jite"]);
        assert_eq!(names("jita", 9), ["Jita"]);
        assert!(names("", 9).is_empty() && names("  ", 9).is_empty() && names("x", 9).is_empty() && names("j", 0).is_empty());
    }

    #[test]
    fn a_name_listed_twice_names_the_later_system_where_it_first_stood() {
        let g = Galaxy::new(vec![sys(1, "Same", 0.5), sys(2, "Other", 0.5), sys(3, "SAME", 0.5)], &[]);
        assert_eq!(g.resolve("same").map(|i| g.system(i).id), Some(3));
        assert_eq!(g.names.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["SAME", "OTHER"]);
    }

    #[test]
    fn gates_lead_both_ways_once_and_in_the_order_listed() {
        let g = Galaxy::new(vec![sys(1, "A", 1.0), sys(2, "B", 1.0), sys(3, "C", 1.0)], &[(1, 3), (1, 2), (3, 1), (2, 3)]);
        assert_eq!(g.neighbours(1), [3, 2]);
        assert_eq!(g.neighbours(2), [1, 3]);
        assert_eq!(g.neighbours(3), [1, 2]);
        assert!(g.neighbours(9).is_empty());
    }

    #[test]
    fn the_baked_map_is_the_whole_of_eves() {
        let g = Galaxy::baked();
        assert_eq!(g.systems().len(), 8490);
        let jita = g.resolve("jita").map(|i| g.system(i)).expect("Jita is on the map");
        assert_eq!((jita.id, jita.name.as_str(), jita.region), (30000142, "Jita", 10000002));
        assert!(jita.sec > 0.9 && jita.sec < 1.0);
        assert!(g.neighbours(jita.id).len() >= 3, "Jita has gates");
    }
}
