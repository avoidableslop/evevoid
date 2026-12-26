//! What eve.xcy.cx's war room makes of the live feeds of ESI: the front line of faction warfare (the systems closest to flipping, by how
//! far their victory points have got), the scoreboard of the militias, how many systems each holds, and the incursions on the board.
//!
//! The front line and the scoreboard are `src/server/services/fw.ts`, replayed: `tools/gen-war.mjs` runs eve's own function on hundreds of
//! boards built to lie on its edges (a threshold of zero, a half that rounds up, a count that overshoots, a row with no points, a system
//! in w-space or one nobody knows) and `tests/parity.rs` requires the same answers from these. The rest is arithmetic small enough to be
//! checked by hand.

mod facs;
mod sec;

pub use facs::{FACS, Faction, MILITIA, color_of, faction, short_of};
pub use sec::{Band, sec_band, sec_color, sec_disp, sec_str};

use evo_esi::{FwStat, FwSystem, Incursion};

/// the states of a system that are on the front line: one that is not under attack is not
pub const HOT: [&str; 3] = ["contested", "captured", "vulnerable"];
/// w-space and abyssal ids start here, and the war zone is all in known space
pub const KSPACE_MAX: u32 = 31_000_000;
/// how many systems the front line shows
pub const FRONT_TOP: usize = 20;

/// JavaScript's `Math.round`: halves go toward positive infinity (so 2.5 is 3 and -2.5 is -2), and 0.49999999999999994 is 0
pub fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// where a system is, as far as the game's data says
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub security: Option<f64>,
}

/// one system on the front line
#[derive(Clone, Debug, PartialEq)]
pub struct FrontRow {
    pub id: u32,
    pub name: String,
    pub security: Option<f64>,
    /// how far the holder has got toward flipping it, 0 to 100
    pub contest: u32,
    pub state: String,
    pub owner: Option<u32>,
    pub occupier: Option<u32>,
}

/// how far along a system is: its victory points over its threshold as a whole percent, held between 0 and 100 (a captured system can
/// overshoot). A system with no threshold is at 0, and so is one whose points are missing.
pub fn contest(victory_points: f64, threshold: f64) -> u32 {
    if threshold > 0.0 { js_round(victory_points / threshold * 100.0).clamp(0.0, 100.0) as u32 } else { 0 }
}

/// the systems of the front line: under attack, in known space, known to the game's data, the twenty furthest along first (equals keep the
/// order ESI gave them)
pub fn front_line(systems: &[FwSystem], place: impl Fn(u32) -> Option<Place>) -> Vec<FrontRow> {
    let mut rows: Vec<FrontRow> = systems
        .iter()
        .filter(|s| HOT.contains(&s.contested.as_str()) && s.system_id < KSPACE_MAX)
        .filter_map(|s| {
            let p = place(s.system_id)?;
            Some(FrontRow {
                id: s.system_id,
                name: p.name,
                security: p.security,
                contest: contest(s.victory_points, s.threshold),
                state: s.contested.clone(),
                owner: s.owner,
                occupier: s.occupier,
            })
        })
        .collect();
    rows.sort_by_key(|a| std::cmp::Reverse(a.contest));
    rows.truncate(FRONT_TOP);
    rows
}

/// how many systems of known space are under attack (contested, vulnerable or captured): the front line shows the furthest along of them
pub fn under_attack(systems: &[FwSystem]) -> usize {
    systems.iter().filter(|s| HOT.contains(&s.contested.as_str()) && s.system_id < KSPACE_MAX).count()
}

/// one faction's line of the scoreboard
#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    pub id: u32,
    pub pilots: f64,
    pub kills_last_week: f64,
    pub victory_points_last_week: f64,
    pub systems_controlled: f64,
}

/// the scoreboard, the most kills last week first (equals keep ESI's order)
pub fn scoreboard(stats: &[FwStat]) -> Vec<Score> {
    let mut rows: Vec<Score> = stats
        .iter()
        .map(|s| Score {
            id: s.faction_id,
            pilots: s.pilots,
            kills_last_week: s.kills_last_week,
            victory_points_last_week: s.victory_points_last_week,
            systems_controlled: s.systems_controlled,
        })
        .collect();
    rows.sort_by(|a, b| b.kills_last_week.total_cmp(&a.kills_last_week));
    rows
}

/// how many of the systems each faction holds (the occupier, whoever owns it), by faction id. They add up to the whole war zone, because a
/// pirate faction can hold a system or two during an insurgency and must be counted or the total stops being 160.
pub fn held(systems: &[FwSystem]) -> Vec<(u32, usize)> {
    let mut out: Vec<(u32, usize)> = Vec::new();
    for s in systems {
        let Some(f) = s.occupier else { continue };
        match out.iter_mut().find(|(id, _)| *id == f) {
            Some((_, n)) => *n += 1,
            None => out.push((f, 1)),
        }
    }
    out.sort_by_key(|(id, _)| *id);
    out
}

/// one incursion of the board
#[derive(Clone, Debug, PartialEq)]
pub struct IncRow {
    pub constellation: u32,
    pub staging: u32,
    pub faction: u32,
    pub state: String,
    /// a whole percent
    pub influence: u32,
    pub boss: bool,
    pub infested: usize,
}

/// the incursions in the order ESI lists them, influence as a whole percent (rounded as JavaScript rounds)
pub fn incursion_rows(incs: &[Incursion]) -> Vec<IncRow> {
    incs.iter()
        .map(|i| IncRow {
            constellation: i.constellation_id,
            staging: i.staging_id,
            faction: i.faction_id,
            state: i.state.clone(),
            influence: js_round(i.influence * 100.0).clamp(0.0, u32::MAX as f64) as u32,
            boss: i.has_boss,
            infested: i.infested.len(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sys(id: u32, state: &str, vp: f64, th: f64, owner: Option<u32>, occupier: Option<u32>) -> FwSystem {
        FwSystem { system_id: id, contested: state.into(), owner, occupier, victory_points: vp, threshold: th }
    }

    fn known(id: u32) -> Option<Place> {
        (id != 999).then(|| Place { name: format!("S{id}"), security: Some(0.5) })
    }

    #[test]
    fn the_systems_under_attack_are_counted_in_known_space_only_and_by_the_same_states_as_the_front_line() {
        let all = [
            sys(1, "contested", 0.0, 0.0, None, None),
            sys(2, "vulnerable", 0.0, 0.0, None, None),
            sys(3, "captured", 0.0, 0.0, None, None),
            sys(4, "uncontested", 0.0, 0.0, None, None),
            sys(KSPACE_MAX, "contested", 0.0, 0.0, None, None),
            sys(KSPACE_MAX - 1, "contested", 0.0, 0.0, None, None),
            sys(5, "something new", 0.0, 0.0, None, None),
        ];
        assert_eq!(under_attack(&all), 4);
        assert_eq!(under_attack(&[]), 0);
        assert_eq!(front_line(&all, |id| Some(Place { name: id.to_string(), security: None })).len(), under_attack(&all));
    }

    #[test]
    fn halves_go_up_the_way_javascript_rounds_them() {
        for (x, want) in [
            (0.5, 1.0),
            (1.5, 2.0),
            (2.5, 3.0),
            (-0.5, 0.0),
            (-1.5, -1.0),
            (-2.5, -2.0),
            (0.49999999999999994, 0.0),
            (0.4, 0.0),
            (0.6, 1.0),
            (7.0, 7.0),
            (-7.0, -7.0),
        ] {
            assert_eq!(js_round(x), want, "{x}");
        }
    }

    #[test]
    fn a_percent_is_whole_held_in_range_and_zero_without_a_threshold() {
        assert_eq!(contest(900.0, 75000.0), 1);
        assert_eq!(contest(1.0, 8.0), 13, "12.5 rounds up");
        assert_eq!(contest(1.0, 200.0), 1, "0.5 rounds up");
        assert_eq!(contest(29.0, 200.0), 14, "29/200 is a hair under 0.145 as a float, so it is divided first and scaled after, as eve does");
        assert_eq!(contest(23.0, 40.0), 57, "57.49999999999999");
        assert_eq!(contest(5.0, 3.0), 100, "an overshoot is held at 100");
        assert_eq!(contest(100.0, 100.0), 100);
        assert_eq!(contest(-5.0, 100.0), 0, "and an undershoot at 0");
        assert_eq!(contest(10.0, 0.0), 0, "no threshold: nothing to measure by");
        assert_eq!(contest(10.0, -4.0), 0);
        assert_eq!(contest(0.0, 3000.0), 0);
    }

    #[test]
    fn the_front_line_is_what_is_under_attack_in_known_space_most_advanced_first() {
        let rows = [
            sys(1, "contested", 10.0, 100.0, Some(500001), Some(500002)),
            sys(2, "uncontested", 99.0, 100.0, Some(500001), Some(500001)),
            sys(3, "vulnerable", 50.0, 100.0, Some(500003), Some(500003)),
            sys(4, "captured", 90.0, 100.0, None, None),
            sys(5, "contested", 50.0, 100.0, Some(500004), Some(500004)),
            sys(999, "contested", 100.0, 100.0, None, None),
            sys(31_000_001, "contested", 100.0, 100.0, None, None),
            sys(31_000_000, "contested", 100.0, 100.0, None, None),
            sys(6, "disputed", 100.0, 100.0, None, None),
        ];
        let f = front_line(&rows, known);
        assert_eq!(f.iter().map(|r| (r.id, r.contest)).collect::<Vec<_>>(), [(4, 90), (3, 50), (5, 50), (1, 10)], "ties keep ESI's order");
        assert_eq!((f[0].name.as_str(), f[0].state.as_str(), f[0].owner, f[0].occupier), ("S4", "captured", None, None));
        assert_eq!(f[3].owner, Some(500001));
        assert_eq!(f[3].occupier, Some(500002));
        assert_eq!(f[3].security, Some(0.5));
    }

    #[test]
    fn the_front_line_stops_at_twenty() {
        let rows: Vec<FwSystem> = (1..=25).map(|i| sys(i, "contested", f64::from(i), 100.0, None, None)).collect();
        let f = front_line(&rows, known);
        assert_eq!(f.len(), FRONT_TOP);
        assert_eq!((f[0].id, f[19].id), (25, 6), "the twenty furthest along");
        assert_eq!(front_line(&rows[..20], known).len(), 20);
        assert_eq!(front_line(&rows[..19], known).len(), 19);
        assert!(front_line(&[], known).is_empty());
    }

    fn stat(id: u32, kills: f64) -> FwStat {
        FwStat { faction_id: id, pilots: f64::from(id), systems_controlled: 1.0, kills_last_week: kills, victory_points_last_week: 2.0 }
    }

    #[test]
    fn the_scoreboard_has_the_most_kills_first_and_ties_in_esis_order() {
        let s = scoreboard(&[stat(1, 5.0), stat(2, 9.0), stat(3, 5.0), stat(4, 0.0)]);
        assert_eq!(s.iter().map(|r| r.id).collect::<Vec<_>>(), [2, 1, 3, 4]);
        assert_eq!((s[0].pilots, s[0].kills_last_week, s[0].victory_points_last_week, s[0].systems_controlled), (2.0, 9.0, 2.0, 1.0));
        assert!(scoreboard(&[]).is_empty());
    }

    #[test]
    fn what_each_faction_holds_adds_up_to_the_war_zone() {
        let rows: Vec<FwSystem> = [500003, 500001, 500003, 500010, 500001, 500003]
            .iter()
            .enumerate()
            .map(|(i, f)| sys(i as u32 + 1, "uncontested", 0.0, 0.0, Some(500001), Some(*f)))
            .chain([sys(9, "uncontested", 0.0, 0.0, Some(500001), None)])
            .collect();
        let h = held(&rows);
        assert_eq!(h, [(500001, 2), (500003, 3), (500010, 1)], "a pirate holding a system is counted, one with no occupier is not");
        assert_eq!(h.iter().map(|(_, n)| n).sum::<usize>(), 6);
        assert!(held(&[]).is_empty());
    }

    #[test]
    fn an_incursion_row_has_whole_percent_influence_and_how_many_systems() {
        let i = |influence: f64, boss: bool, n: usize| Incursion {
            constellation_id: 7,
            faction_id: 500019,
            has_boss: boss,
            infested: (0..n as u32).collect(),
            influence,
            staging_id: 9,
            state: "mobilizing".into(),
        };
        let rows = incursion_rows(&[i(0.5, true, 7), i(0.0868333394, false, 6), i(1.0, false, 0), i(0.125, false, 1), i(0.005, false, 1)]);
        assert_eq!(rows.iter().map(|r| r.influence).collect::<Vec<_>>(), [50, 9, 100, 13, 1], "12.5 and 0.5 round up");
        assert_eq!(rows.iter().map(|r| r.infested).collect::<Vec<_>>(), [7, 6, 0, 1, 1]);
        assert_eq!((rows[0].constellation, rows[0].staging, rows[0].faction, rows[0].state.as_str(), rows[0].boss), (7, 9, 500019, "mobilizing", true));
        assert!(!rows[1].boss);
        assert!(incursion_rows(&[]).is_empty());
    }

    #[test]
    fn the_seven_factions_are_named_and_the_four_militias_are_among_them() {
        assert_eq!(faction(500001).map(|f| (f.name, f.short)), Some(("Caldari State", "Caldari")));
        assert_eq!(faction(500019).map(|f| f.short), Some("Sansha"));
        assert!(faction(500005).is_none() && faction(0).is_none());
        assert!(MILITIA.iter().all(|m| faction(*m).is_some()));
        assert_eq!(FACS.len(), 7);
    }
}
