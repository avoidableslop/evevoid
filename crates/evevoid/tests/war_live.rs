//! The war room desk's boards against CCP's real ESI, by hand: `cargo test -p evevoid --test war_live -- --ignored --nocapture`. It needs
//! the network and is left out of the gate. What is checked is what must hold of any war ESI shows, not figures that change by the
//! minute; `--nocapture` prints the board it read so that it can be put beside another reading of the same routes.

use evevoid::war::model::{front, incursions, militias, tiles};
use evo_war::{FRONT_TOP, MILITIA, held, under_attack};

#[test]
#[ignore = "talks to the real ESI"]
fn the_real_war_reads_into_boards_that_hold_together() {
    let esi = evo_esi::Esi::live();
    let sde = evo_sde::Sde::get();
    let systems = esi.fw_systems().expect("ESI answers /fw/systems/");
    let stats = esi.fw_stats().expect("ESI answers /fw/stats/");
    let incs = esi.incursions().expect("ESI answers /incursions/");
    let (sys, stat) = (&systems.rows, &stats.rows);

    // every system of the war zone is held by someone, and the counts add up to the zone
    assert!(sys.len() > 100, "{} systems in the war zone", sys.len());
    let counts = held(sys);
    assert_eq!(counts.iter().map(|(_, n)| n).sum::<usize>(), sys.iter().filter(|s| s.occupier.is_some()).count());
    let (tiles, others) = tiles(sys, stat);
    assert_eq!(tiles.iter().map(|t| t.held).sum::<usize>() + others, sys.iter().filter(|s| s.occupier.is_some()).count());
    assert!(tiles.iter().all(|t| t.held > 0), "each militia holds something: {tiles:?}");
    assert!(tiles.iter().all(|t| t.pilots.is_some()), "and has its stats");

    // the front line: at most twenty, furthest along first, every one a known system under attack, a whole percent
    let line = front(sys, sde);
    assert!(line.len() <= FRONT_TOP && line.len() <= under_attack(sys));
    assert!(line.windows(2).all(|w| w[0].row.contest >= w[1].row.contest), "furthest along first");
    assert!(line.iter().all(|f| f.row.contest <= 100 && f.region != "-" && f.row.security.is_some()));

    // the militias: the four of the zone, kills and points that are counts
    let board = militias(stat);
    assert!(MILITIA.iter().all(|id| board.iter().any(|m| m.score.id == *id)), "all four militias are on the scoreboard");
    assert!(board.windows(2).all(|w| w[0].score.kills_last_week >= w[1].score.kills_last_week));

    // the incursions: each in a constellation the map knows, staging in a system it knows, influence a whole percent
    let inc = incursions(&incs.rows, sde);
    assert!(inc.iter().all(|i| !i.name.starts_with('#') && !i.staging.starts_with('#') && i.region != "-"), "unknown places: {inc:?}");
    assert!(inc.iter().all(|i| i.row.influence <= 100 && i.row.infested > 0));

    println!("systems in the war zone: {}, under attack: {}", sys.len(), under_attack(sys));
    for t in &tiles {
        println!("{:>9} holds {:>3}  pilots {:?}", t.name, t.held, t.pilots);
    }
    println!("held by anyone else: {others}");
    for f in &line {
        println!("{:>14} {:<12} {:>3}% {:?} -> {:?} {}", f.row.name, f.region, f.row.contest, f.row.owner, f.row.occupier, f.row.state);
    }
    for m in &board {
        println!(
            "{:<20} kills {:>7} points {:>9} pilots {:>5} systems {}",
            m.name, m.score.kills_last_week, m.score.victory_points_last_week, m.score.pilots, m.score.systems_controlled
        );
    }
    for i in &inc {
        println!(
            "{:<14} {:<12} staging {:<10} {:>11} {:>3}% boss {} systems {}",
            i.name, i.region, i.staging, i.row.state, i.row.influence, i.row.boss, i.row.infested
        );
    }
}
