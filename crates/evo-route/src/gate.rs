//! The gate path (`findGatePath` of eve's `route-graph.ts`): the fewest jumps, or, in the safe mode, the path that treats a low-security
//! system as the price of six jumps and a null-security one as twelve, so that it leaves high security only when that saves a good deal.

use std::collections::{HashMap, HashSet};

use crate::{Band, Galaxy, band};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// as few jumps as there are
    Shortest,
    /// keeps to high security unless leaving it shortens the trip enough to be worth it
    Secure,
}

/// one stop on a route
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leg {
    /// the place of the system in the galaxy's list
    pub system: usize,
    /// the number of this stop on the way (the start is 0)
    pub jumps: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub legs: Vec<Leg>,
    pub jumps: usize,
    pub mode: Mode,
    pub found: bool,
}

/// what entering a system costs, by its security: free in high security (0.45 and up, which shows as 0.5), six in low, twelve in null and
/// anywhere else
fn weight(sec: f64) -> u32 {
    match band(sec) {
        Band::High => 1,
        Band::Low => 6,
        Band::Null => 12,
    }
}

/// the largest weight is 12, so thirteen rings of distances suffice
const RINGS: usize = 13;

impl Galaxy {
    /// the way from one system to another (both given by their place in the list). The same system is a route of no jumps. A gate that leads
    /// to a system the list does not have is walked as null security and left out of the answer.
    pub fn find_gate_path(&self, from: usize, to: usize, mode: Mode) -> Route {
        let (from_id, to_id) = (self.systems[from].id, self.systems[to].id);
        if from_id == to_id {
            return Route { legs: vec![Leg { system: from, jumps: 0 }], jumps: 0, mode, found: true };
        }
        let mut prev: HashMap<u32, u32> = HashMap::new();
        let mut dist: HashMap<u32, u32> = HashMap::from([(from_id, 0)]);
        let mut seen: HashSet<u32> = HashSet::new();
        // a ring for each distance modulo thirteen, taken last in first out; an entry carries the distance it was pushed at, as two
        // reachings of one system land in the same ring and the stale one must not finish the system with the worse path
        let mut rings: Vec<Vec<(u32, u32)>> = vec![Vec::new(); RINGS];
        let mut cur = 0_usize;
        rings[0].push((from_id, 0));
        while rings.iter().any(|r| !r.is_empty()) {
            while rings[cur % RINGS].is_empty() {
                cur += 1;
            }
            let Some((id, d)) = rings[cur % RINGS].pop() else { continue };
            if seen.contains(&id) || dist.get(&id) != Some(&d) {
                continue;
            }
            seen.insert(id);
            if id == to_id {
                break;
            }
            for &nb in self.neighbours(id) {
                let w = match mode {
                    Mode::Secure => weight(self.index_of(nb).map_or(0.0, |i| self.systems[i].sec)),
                    Mode::Shortest => 1,
                };
                let nd = d + w;
                if nd < dist.get(&nb).copied().unwrap_or(u32::MAX) {
                    dist.insert(nb, nd);
                    prev.insert(nb, id);
                    rings[nd as usize % RINGS].push((nb, nd));
                }
            }
        }
        if !prev.contains_key(&to_id) {
            return Route { legs: Vec::new(), jumps: 0, mode, found: false };
        }
        let mut path = vec![to_id];
        let mut p = to_id;
        while p != from_id {
            p = prev[&p];
            path.push(p);
        }
        path.reverse();
        // a stop the list does not have is dropped, and the stops after it keep their numbers
        let legs: Vec<Leg> = path.iter().enumerate().filter_map(|(i, id)| Some(Leg { system: self.index_of(*id)?, jumps: i })).collect();
        Route { jumps: legs.len().saturating_sub(1), found: !legs.is_empty(), legs, mode }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sys;
    use crate::tests::sys;

    fn chain(secs: &[f64], jumps: &[(u32, u32)]) -> Galaxy {
        Galaxy::new(secs.iter().enumerate().map(|(i, s)| sys(i as u32 + 1, &format!("S{}", i + 1), *s)).collect::<Vec<Sys>>(), jumps)
    }

    fn ids(g: &Galaxy, r: &Route) -> Vec<u32> {
        r.legs.iter().map(|l| g.system(l.system).id).collect()
    }

    #[test]
    fn the_prices_of_leaving_high_security() {
        assert_eq!([1.0, 0.45, 0.449_9, 0.1, 1e-9, 0.0, -1.0, f64::NAN].map(weight), [1, 1, 6, 6, 6, 12, 12, 12]);
    }

    #[test]
    fn the_same_system_is_a_route_of_no_jumps() {
        let g = chain(&[1.0], &[]);
        let r = g.find_gate_path(0, 0, Mode::Secure);
        assert_eq!((r.found, r.jumps, r.legs), (true, 0, vec![Leg { system: 0, jumps: 0 }]));
    }

    #[test]
    fn two_systems_without_a_gate_between_them_have_no_route() {
        let g = chain(&[1.0, 1.0, 1.0], &[(1, 2)]);
        assert_eq!(g.find_gate_path(0, 2, Mode::Shortest), Route { legs: vec![], jumps: 0, mode: Mode::Shortest, found: false });
    }

    #[test]
    fn the_short_way_through_low_security_loses_to_a_longer_way_round_in_the_safe_mode_only() {
        // 1 - 2(low) - 4 is two jumps; 1 - 3 - 5 - 6 - 4 is four, all high
        let g = chain(&[1.0, 0.2, 0.9, 1.0, 0.9, 0.9], &[(1, 2), (2, 4), (1, 3), (3, 5), (5, 6), (6, 4)]);
        let (a, b) = (g.index_of(1).unwrap(), g.index_of(4).unwrap());
        assert_eq!(ids(&g, &g.find_gate_path(a, b, Mode::Shortest)), [1, 2, 4]);
        let safe = g.find_gate_path(a, b, Mode::Secure);
        assert_eq!((ids(&g, &safe), safe.jumps), (vec![1, 3, 5, 6, 4], 4));
    }

    /// 1 to 3 through the low-security system 2 (two jumps, cost 7), or round by `k` jumps through high security (cost `k`)
    fn low_or_round(k: u32) -> Galaxy {
        let mut secs = vec![1.0, 0.3, 1.0];
        let mut jumps = vec![(1, 2), (2, 3)];
        let mut last = 1;
        for n in 0..k - 1 {
            secs.push(1.0);
            let id = 4 + n;
            jumps.push((last, id));
            last = id;
        }
        jumps.push((last, 3));
        chain(&secs, &jumps)
    }

    #[test]
    fn low_security_is_worth_it_when_the_way_round_costs_more_than_seven() {
        // the low-security way costs six for the system and one for the next: seven
        for (k, via_low) in [(2, false), (5, false), (6, false), (8, true), (9, true), (14, true)] {
            let g = low_or_round(k);
            let got = ids(&g, &g.find_gate_path(0, 2, Mode::Secure));
            assert_eq!(got.contains(&2), via_low, "round by {k} jumps: {got:?}");
            assert_eq!(got.len(), if via_low { 3 } else { k as usize + 1 }, "{got:?}");
        }
        let g = low_or_round(6);
        assert_eq!(ids(&g, &g.find_gate_path(0, 2, Mode::Shortest)), [1, 2, 3], "the shortest way takes the low-security one whatever the way round");
    }

    #[test]
    fn of_two_equal_routes_the_one_through_the_gate_listed_last_wins() {
        // the rings are last in, first out: the neighbour pushed last is finished first, and reaches the end first
        let g = chain(&[1.0, 1.0, 1.0, 1.0], &[(1, 2), (1, 3), (2, 4), (3, 4)]);
        assert_eq!(ids(&g, &g.find_gate_path(0, 3, Mode::Shortest)), [1, 3, 4]);
        let g = chain(&[1.0, 1.0, 1.0, 1.0], &[(1, 3), (1, 2), (2, 4), (3, 4)]);
        assert_eq!(ids(&g, &g.find_gate_path(0, 3, Mode::Shortest)), [1, 2, 4]);
    }

    #[test]
    fn a_gate_to_a_system_the_list_lacks_is_walked_but_not_shown() {
        // system 9 is not listed: the only way from 1 to 2 goes through it
        let g = chain(&[1.0, 1.0], &[(1, 9), (9, 2)]);
        let r = g.find_gate_path(0, 1, Mode::Shortest);
        assert_eq!((r.found, r.jumps, ids(&g, &r)), (true, 1, vec![1, 2]));
        // the stop that is left out leaves its number unused: 1 is stop 0 and 2 is stop 2
        assert_eq!(r.legs.iter().map(|l| l.jumps).collect::<Vec<_>>(), [0, 2]);
        // in the safe mode the unknown system costs twelve, and a listed low-security one only six
        let g = chain(&[1.0, 1.0, 0.2], &[(1, 9), (9, 2), (1, 3), (3, 2)]);
        assert_eq!(ids(&g, &g.find_gate_path(0, 1, Mode::Secure)), [1, 3, 2]);
        assert_eq!(ids(&g, &g.find_gate_path(0, 1, Mode::Shortest)), [1, 3, 2], "two jumps either way: the gate listed last wins");
        let g = chain(&[1.0, 1.0, 0.2], &[(1, 3), (3, 2), (1, 9), (9, 2)]);
        assert_eq!(ids(&g, &g.find_gate_path(0, 1, Mode::Shortest)), [1, 2], "through the unlisted one, which is left out");
    }

    #[test]
    fn what_a_system_costs_is_what_entering_it_costs_not_leaving_it() {
        // 2 is null security: 12 to enter, by the gate from 1 or by the way round through 3 (which costs one more)
        let g = chain(&[1.0, -0.5, 1.0], &[(1, 2), (1, 3), (3, 2)]);
        assert_eq!(ids(&g, &g.find_gate_path(0, 1, Mode::Secure)), [1, 2]);
        // a start in null security costs nothing: it is not entered
        let g = chain(&[-0.5, 1.0], &[(1, 2)]);
        assert_eq!(ids(&g, &g.find_gate_path(0, 1, Mode::Secure)), [1, 2]);
    }

    #[test]
    fn the_baked_map_routes_jita_to_amarr_in_high_security() {
        let g = Galaxy::baked();
        let (jita, amarr) = (g.resolve("jita").unwrap(), g.resolve("amarr").unwrap());
        for mode in [Mode::Shortest, Mode::Secure] {
            let r = g.find_gate_path(jita, amarr, mode);
            assert!(r.found && r.jumps >= 10 && r.jumps <= 14, "{r:?}");
            assert_eq!((g.system(r.legs[0].system).name.as_str(), g.system(r.legs[r.jumps].system).name.as_str()), ("Jita", "Amarr"));
            assert!(r.legs.iter().enumerate().all(|(i, l)| l.jumps == i), "no stop was dropped");
        }
    }
}
