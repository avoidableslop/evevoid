//! What the war room desk reads and decides, with no window and no clock: the front line and the militias of faction warfare, and the
//! incursions on the board, named from the game's data, and how each table orders itself.
//!
//! The arithmetic is `evo-war`'s (eve's own `fwBoard`, replayed); this adds the names (a system's region, a constellation, a faction), the
//! columns, and the words of the status line. Where this differs from eve's board, on purpose: the region of each system is shown, and a
//! system held by the faction that owns it says so instead of printing the same name twice.

use evo_core::format::dur_long;
use evo_esi::{FwStat, FwSystem, Incursion};
use evo_sde::Sde;
use evo_war::{FrontRow, IncRow, MILITIA, Place, Score, faction, front_line, held, incursion_rows, scoreboard, short_of};

use crate::grid::{Dir, Order, arrange, cmp_num, cmp_text};

/// a name that is not in the game's data
const UNKNOWN: &str = "-";

/// at most `n` characters of `s`, the last of them an ellipsis when something was cut
fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n.saturating_sub(1)).collect::<String>()) }
}

// ---- the front line ----------------------------------------------------------------------------------------------------------------------

/// one system of the front line, named and placed
#[derive(Clone, Debug, PartialEq)]
pub struct Front {
    pub row: FrontRow,
    pub region: String,
}

/// the front line: the twenty systems furthest along toward flipping, with the region each is in
pub fn front(systems: &[FwSystem], sde: &Sde) -> Vec<Front> {
    let place = |id: u32| sde.system(id).map(|s| Place { name: s.name.to_string(), security: s.security });
    front_line(systems, place)
        .into_iter()
        .map(|row| {
            let region = sde.system(row.id).and_then(|s| sde.region(s.region)).map_or(UNKNOWN.to_string(), |r| r.name.to_string());
            Front { row, region }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrontCol {
    System,
    Region,
    Sec,
    Contest,
    War,
    State,
}

impl FrontCol {
    /// whether the column sorts as words (A to Z first) or as numbers (most first)
    pub fn words(self) -> bool {
        !matches!(self, FrontCol::Sec | FrontCol::Contest)
    }
}

/// who holds a system, as one line: the owner and the occupier when they differ
pub fn war_text(owner: Option<u32>, occupier: Option<u32>) -> String {
    let name = |id: Option<u32>| id.map_or(UNKNOWN.to_string(), short_of);
    match (owner, occupier) {
        (a, b) if a == b => name(a),
        (a, b) => format!("{} → {}", name(a), name(b)),
    }
}

/// what the order of the war column goes by: the owner's name then the occupier's, as the web sorts it
fn war_key(f: &Front) -> String {
    let name = |id: Option<u32>| id.map_or(UNKNOWN.to_string(), short_of);
    format!("{}{}", name(f.row.owner), name(f.row.occupier))
}

pub fn front_order(rows: &[Front], o: Order<FrontCol>) -> Vec<usize> {
    let Some((col, dir)) = o.0 else { return (0..rows.len()).collect() };
    arrange(rows, |a, b| match col {
        FrontCol::System => cmp_text(Some(&a.row.name), Some(&b.row.name), dir),
        FrontCol::Region => cmp_text(Some(&a.region), Some(&b.region), dir),
        FrontCol::Sec => cmp_num(a.row.security, b.row.security, dir),
        FrontCol::Contest => cmp_num(Some(f64::from(a.row.contest)), Some(f64::from(b.row.contest)), dir),
        FrontCol::War => cmp_text(Some(&war_key(a)), Some(&war_key(b)), dir),
        FrontCol::State => cmp_text(Some(&a.row.state), Some(&b.row.state), dir),
    })
}

// ---- the militias ------------------------------------------------------------------------------------------------------------------------

/// one militia's line of the scoreboard, with its name
#[derive(Clone, Debug, PartialEq)]
pub struct Militia {
    pub score: Score,
    pub name: String,
}

pub fn militias(stats: &[FwStat]) -> Vec<Militia> {
    scoreboard(stats)
        .into_iter()
        .map(|score| {
            let name = faction(score.id).map_or_else(|| format!("faction {}", score.id), |f| f.name.to_string());
            Militia { score, name }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MilitiaCol {
    Militia,
    Systems,
    Pilots,
    Kills,
    Points,
}

impl MilitiaCol {
    pub fn words(self) -> bool {
        self == MilitiaCol::Militia
    }
}

pub fn militia_order(rows: &[Militia], o: Order<MilitiaCol>) -> Vec<usize> {
    let Some((col, dir)) = o.0 else { return (0..rows.len()).collect() };
    arrange(rows, |a, b| match col {
        MilitiaCol::Militia => cmp_text(Some(&a.name), Some(&b.name), dir),
        MilitiaCol::Systems => cmp_num(Some(a.score.systems_controlled), Some(b.score.systems_controlled), dir),
        MilitiaCol::Pilots => cmp_num(Some(a.score.pilots), Some(b.score.pilots), dir),
        MilitiaCol::Kills => cmp_num(Some(a.score.kills_last_week), Some(b.score.kills_last_week), dir),
        MilitiaCol::Points => cmp_num(Some(a.score.victory_points_last_week), Some(b.score.victory_points_last_week), dir),
    })
}

/// what one militia's tile says: how many systems it holds now (the occupier, whoever owns them), and its pilots when the stats came
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub id: u32,
    pub name: &'static str,
    pub held: usize,
    pub pilots: Option<f64>,
}

/// the four militias' tiles, in the order of the war (Caldari, Minmatar, Amarr, Gallente), and how many systems are held by anyone else
pub fn tiles(systems: &[FwSystem], stats: &[FwStat]) -> (Vec<Tile>, usize) {
    let counts = held(systems);
    let count = |id: u32| counts.iter().find(|(f, _)| *f == id).map_or(0, |(_, n)| *n);
    let tiles: Vec<Tile> = MILITIA
        .iter()
        .map(|&id| Tile {
            id,
            name: faction(id).map_or("?", |f| f.short),
            held: count(id),
            pilots: stats.iter().find(|s| s.faction_id == id).map(|s| s.pilots),
        })
        .collect();
    let others = counts.iter().filter(|(f, _)| !MILITIA.contains(f)).map(|(_, n)| *n).sum();
    (tiles, others)
}

// ---- the incursions ----------------------------------------------------------------------------------------------------------------------

/// one incursion of the board, named
#[derive(Clone, Debug, PartialEq)]
pub struct Inc {
    pub row: IncRow,
    pub name: String,
    pub region: String,
    pub staging: String,
}

pub fn incursions(list: &[Incursion], sde: &Sde) -> Vec<Inc> {
    incursion_rows(list)
        .into_iter()
        .map(|row| {
            let con = sde.constellation(row.constellation);
            Inc {
                name: con.map_or_else(|| format!("#{}", row.constellation), |c| c.name.to_string()),
                region: con.and_then(|c| sde.region(c.region)).map_or(UNKNOWN.to_string(), |r| r.name.to_string()),
                staging: sde.system(row.staging).map_or_else(|| format!("#{}", row.staging), |s| s.name.to_string()),
                row,
            }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncCol {
    Constellation,
    Region,
    Staging,
    Systems,
    Phase,
    Boss,
    Influence,
}

impl IncCol {
    pub fn words(self) -> bool {
        matches!(self, IncCol::Constellation | IncCol::Region | IncCol::Staging | IncCol::Phase)
    }
}

pub fn inc_order(rows: &[Inc], o: Order<IncCol>) -> Vec<usize> {
    let Some((col, dir)) = o.0 else { return (0..rows.len()).collect() };
    arrange(rows, |a, b| match col {
        IncCol::Constellation => cmp_text(Some(&a.name), Some(&b.name), dir),
        IncCol::Region => cmp_text(Some(&a.region), Some(&b.region), dir),
        IncCol::Staging => cmp_text(Some(&a.staging), Some(&b.staging), dir),
        IncCol::Systems => cmp_num(Some(a.row.infested as f64), Some(b.row.infested as f64), dir),
        IncCol::Phase => cmp_text(Some(&a.row.state), Some(&b.row.state), dir),
        IncCol::Boss => cmp_num(Some(f64::from(u8::from(a.row.boss))), Some(f64::from(u8::from(b.row.boss))), dir),
        IncCol::Influence => cmp_num(Some(f64::from(a.row.influence)), Some(f64::from(b.row.influence)), dir),
    })
}

/// the word for a count: one of a thing, or more
pub fn plural(n: usize, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

/// the three tiles over the incursions: how many are on the board, how many systems they infest, how many have their boss
pub fn inc_counts(rows: &[Inc]) -> (usize, usize, usize) {
    (rows.len(), rows.iter().map(|r| r.row.infested).sum(), rows.iter().filter(|r| r.row.boss).count())
}

// ---- the status line ---------------------------------------------------------------------------------------------------------------------

/// what the feed says about the routes a page reads: how many are in, how old, and any trouble
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub got: usize,
    pub of: usize,
    /// when the oldest answer in was asked for
    pub fetched: Option<u64>,
    pub error: Option<String>,
    pub quiet_until: Option<u64>,
}

/// how loud the status line is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Faint,
    Warn,
    Bad,
}

/// what a page knows of the routes it needs: for each, when it was asked for if it has come, and why it failed if it did; and until when
/// ESI asked to be left alone
pub fn status_of(routes: &[(Option<u64>, Option<&str>)], quiet_until: Option<u64>) -> Status {
    Status {
        got: routes.iter().filter(|(at, _)| at.is_some()).count(),
        of: routes.len(),
        fetched: routes.iter().filter_map(|(at, _)| *at).min(),
        error: routes.iter().find_map(|(_, e)| e.map(str::to_string)),
        quiet_until,
    }
}

pub fn status_line(status: &Status, now: u64) -> (String, Tone) {
    match status {
        Status { quiet_until: Some(q), .. } if *q > now => (format!("ESI asked for quiet  ·  {} left", dur_long((*q - now) as f64)), Tone::Warn),
        Status { error: Some(e), got: 0, .. } => (cut(e, 80), Tone::Bad),
        Status { error: Some(e), got, of, .. } if got < of => (format!("{got} of {of} in  ·  {}", cut(e, 56)), Tone::Warn),
        Status { got, of, .. } if got < of => (format!("asking ESI…  {got} of {of} in"), Tone::Faint),
        Status { fetched: Some(f), error, .. } => {
            let mut s = format!("read {} ago", dur_long(now.saturating_sub(*f) as f64));
            if error.is_some() {
                s.push_str("  ·  last refresh failed");
            }
            (s, if error.is_some() { Tone::Warn } else { Tone::Faint })
        }
        _ => ("asking ESI…".to_string(), Tone::Faint),
    }
}

/// why a table has nothing to show yet: ESI has not answered, or its answer failed (said in ESI's own terms, and never as an empty board)
pub fn missing(error: Option<&str>) -> (String, bool) {
    match error {
        Some(e) => (cut(e, 120), true),
        None => ("asking ESI…".to_string(), false),
    }
}

/// the direction a table starts in, which is the way the web shows it
pub fn front_start() -> Order<FrontCol> {
    Order(Some((FrontCol::Contest, Dir::Down)))
}

pub fn militia_start() -> Order<MilitiaCol> {
    Order(Some((MilitiaCol::Kills, Dir::Down)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use evo_esi::{FwStat, FwSystem, Incursion};

    fn names<T>(rows: &[T], at: &[usize], name: impl Fn(&T) -> &str) -> Vec<String> {
        at.iter().map(|i| name(&rows[*i]).to_string()).collect()
    }

    #[allow(clippy::too_many_arguments, reason = "a test row is all of its columns")]
    fn row(id: u32, name: &str, region: &str, sec: Option<f64>, contest: u32, state: &str, owner: Option<u32>, occupier: Option<u32>) -> Front {
        Front { row: FrontRow { id, name: name.into(), security: sec, contest, state: state.into(), owner, occupier }, region: region.into() }
    }

    fn fw(id: u32, state: &str, vp: f64, th: f64, owner: Option<u32>, occupier: Option<u32>) -> FwSystem {
        FwSystem { system_id: id, contested: state.into(), owner, occupier, victory_points: vp, threshold: th }
    }

    fn stat(id: u32, pilots: f64, kills: f64, points: f64, held: f64) -> FwStat {
        FwStat { faction_id: id, pilots, systems_controlled: held, kills_last_week: kills, victory_points_last_week: points }
    }

    const JITA: u32 = 30000142;

    #[test]
    fn a_front_line_system_is_named_and_placed_by_the_games_own_map() {
        let sde = Sde::get();
        let systems = [fw(JITA, "contested", 500.0, 1000.0, Some(500001), Some(500004)), fw(99, "contested", 1.0, 2.0, None, None)];
        let rows = front(&systems, sde);
        assert_eq!(rows.len(), 1, "a system the map does not know is not drawn");
        assert_eq!((rows[0].row.name.as_str(), rows[0].region.as_str(), rows[0].row.contest), ("Jita", "The Forge", 50));
        assert_eq!(rows[0].row.security.map(|s| (s * 10.0).round()), Some(9.0));
    }

    #[test]
    fn who_holds_a_system_is_one_name_when_the_owner_holds_it_and_two_when_it_is_taken() {
        assert_eq!(war_text(Some(500001), Some(500001)), "Caldari");
        assert_eq!(war_text(Some(500001), Some(500004)), "Caldari → Gallente");
        assert_eq!(war_text(None, None), "-");
        assert_eq!(war_text(None, Some(500003)), "- → Amarr");
        assert_eq!(war_text(Some(500012), Some(500012)), "#500012");
    }

    #[test]
    fn the_front_line_orders_by_each_column_and_by_none() {
        let rows = vec![
            row(1, "bea", "Placid", Some(0.4), 30, "contested", Some(500001), Some(500004)),
            row(2, "Al", "Derelik", Some(0.9), 90, "vulnerable", Some(500003), Some(500003)),
            row(3, "cy", "Black Rise", None, 60, "captured", Some(500002), Some(500002)),
            row(4, "Di", "Placid", Some(0.5), 10, "contested", Some(500003), Some(500001)),
        ];
        let by = |c: FrontCol, d: Dir| names(&rows, &front_order(&rows, Order(Some((c, d)))), |r| &r.row.name);
        assert_eq!(names(&rows, &front_order(&rows, Order(None)), |r| &r.row.name), ["bea", "Al", "cy", "Di"], "no order: as they came");
        assert_eq!(by(FrontCol::System, Dir::Up), ["Al", "bea", "cy", "Di"]);
        assert_eq!(by(FrontCol::System, Dir::Down), ["Di", "cy", "bea", "Al"]);
        assert_eq!(by(FrontCol::Region, Dir::Up), ["cy", "Al", "bea", "Di"], "Black Rise, Derelik, Placid twice (as they came)");
        assert_eq!(by(FrontCol::Sec, Dir::Down), ["Al", "Di", "bea", "cy"], "no security sinks last");
        assert_eq!(by(FrontCol::Sec, Dir::Up), ["bea", "Di", "Al", "cy"]);
        assert_eq!(by(FrontCol::Contest, Dir::Down), ["Al", "cy", "bea", "Di"]);
        assert_eq!(by(FrontCol::Contest, Dir::Up), ["Di", "bea", "cy", "Al"]);
        assert_eq!(by(FrontCol::State, Dir::Up), ["cy", "bea", "Di", "Al"], "captured, contested (twice, as they came), vulnerable");
        // the owner's name then the occupier's: AmarrAmarr, AmarrCaldari, CaldariGallente, MinmatarMinmatar
        assert_eq!(by(FrontCol::War, Dir::Up), ["Al", "Di", "bea", "cy"]);
        assert_eq!(by(FrontCol::War, Dir::Down), ["cy", "bea", "Di", "Al"]);
        assert!(FrontCol::System.words() && FrontCol::Region.words() && FrontCol::War.words() && FrontCol::State.words());
        assert!(!FrontCol::Sec.words() && !FrontCol::Contest.words());
    }

    #[test]
    fn the_start_orders_keep_the_boards_own_order() {
        // ties keep the order they came, so the front line's start is the order the board was built in
        let rows = vec![
            row(1, "a", "r", None, 50, "contested", None, None),
            row(2, "b", "r", None, 80, "contested", None, None),
            row(3, "c", "r", None, 50, "contested", None, None),
        ];
        assert_eq!(front_order(&rows, front_start()), [1, 0, 2]);
        assert_eq!(front_start().0, Some((FrontCol::Contest, Dir::Down)));
        assert_eq!(militia_start().0, Some((MilitiaCol::Kills, Dir::Down)));
    }

    #[test]
    fn a_militia_is_named_and_the_scoreboard_orders_by_each_column() {
        let stats = [stat(500002, 10.0, 5.0, 900.0, 3.0), stat(500001, 30.0, 9.0, 100.0, 1.0), stat(500012, 20.0, 7.0, 500.0, 2.0)];
        let rows = militias(&stats);
        assert_eq!(rows.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Caldari State", "faction 500012", "Minmatar Republic"], "most kills first");
        let by = |c: MilitiaCol, d: Dir| names(&rows, &militia_order(&rows, Order(Some((c, d)))), |m| &m.name);
        assert_eq!(names(&rows, &militia_order(&rows, Order(None)), |m| &m.name), ["Caldari State", "faction 500012", "Minmatar Republic"]);
        assert_eq!(by(MilitiaCol::Militia, Dir::Up), ["Caldari State", "faction 500012", "Minmatar Republic"]);
        assert_eq!(by(MilitiaCol::Militia, Dir::Down), ["Minmatar Republic", "faction 500012", "Caldari State"]);
        assert_eq!(by(MilitiaCol::Systems, Dir::Down), ["Minmatar Republic", "faction 500012", "Caldari State"]);
        assert_eq!(by(MilitiaCol::Pilots, Dir::Down), ["Caldari State", "faction 500012", "Minmatar Republic"]);
        assert_eq!(by(MilitiaCol::Kills, Dir::Up), ["Minmatar Republic", "faction 500012", "Caldari State"]);
        assert_eq!(by(MilitiaCol::Points, Dir::Down), ["Minmatar Republic", "faction 500012", "Caldari State"]);
        assert!(
            MilitiaCol::Militia.words()
                && !MilitiaCol::Systems.words()
                && !MilitiaCol::Pilots.words()
                && !MilitiaCol::Kills.words()
                && !MilitiaCol::Points.words()
        );
    }

    #[test]
    fn a_tile_counts_the_systems_each_militia_holds_and_the_rest_are_pirates() {
        let systems = [
            fw(1, "uncontested", 0.0, 0.0, Some(500001), Some(500001)),
            fw(2, "contested", 0.0, 0.0, Some(500001), Some(500004)),
            fw(3, "uncontested", 0.0, 0.0, Some(500004), Some(500004)),
            fw(4, "uncontested", 0.0, 0.0, Some(500003), Some(500010)),
            fw(5, "uncontested", 0.0, 0.0, Some(500003), None),
        ];
        let (tiles, others) = tiles(&systems, &[stat(500004, 12.0, 0.0, 0.0, 0.0)]);
        assert_eq!(tiles.iter().map(|t| (t.name, t.held)).collect::<Vec<_>>(), [("Caldari", 1), ("Minmatar", 0), ("Amarr", 0), ("Gallente", 2)]);
        assert_eq!(others, 1, "the pirates' system; one with no occupier is nobody's");
        assert_eq!(tiles.iter().map(|t| t.pilots).collect::<Vec<_>>(), [None, None, None, Some(12.0)]);
        assert_eq!(tiles[0].id, 500001);
        let (none, others) = self::tiles(&[], &[]);
        assert!(none.iter().all(|t| t.held == 0) && others == 0);
    }

    fn inc(constellation: u32, staging: u32, state: &str, influence: f64, boss: bool, systems: usize) -> Incursion {
        Incursion {
            constellation_id: constellation,
            faction_id: 500019,
            has_boss: boss,
            infested: (0..systems as u32).map(|i| 30000000 + i).collect(),
            influence,
            staging_id: staging,
            state: state.into(),
        }
    }

    #[test]
    fn an_incursion_is_named_by_its_constellation_and_staging_system() {
        let sde = Sde::get();
        let con = sde.system(JITA).unwrap().constellation;
        let rows = incursions(&[inc(con, JITA, "mobilizing", 0.675, true, 4), inc(1, 2, "established", 0.0, false, 0)], sde);
        assert_eq!((rows[0].name.as_str(), rows[0].region.as_str(), rows[0].staging.as_str()), ("Kimotoro", "The Forge", "Jita"));
        assert_eq!((rows[0].row.influence, rows[0].row.infested, rows[0].row.boss), (68, 4, true), "influence is a whole percent, as JavaScript rounds");
        assert_eq!((rows[1].name.as_str(), rows[1].region.as_str(), rows[1].staging.as_str()), ("#1", "-", "#2"), "an id the map does not know");
    }

    #[test]
    fn the_incursions_order_by_each_column_and_by_none_and_the_tiles_count_them() {
        let sde = Sde::get();
        let con = sde.system(JITA).unwrap().constellation;
        let list = [inc(con, JITA, "withdrawing", 0.1, false, 2), inc(7, 8, "established", 0.9, true, 6), inc(3, 4, "mobilizing", 0.5, true, 4)];
        let rows = incursions(&list, sde);
        let by = |c: IncCol, d: Dir| names(&rows, &inc_order(&rows, Order(Some((c, d)))), |r| &r.name);
        assert_eq!(names(&rows, &inc_order(&rows, Order(None)), |r| &r.name), ["Kimotoro", "#7", "#3"], "ESI's order");
        assert_eq!(by(IncCol::Constellation, Dir::Up), ["#3", "#7", "Kimotoro"]);
        assert_eq!(by(IncCol::Constellation, Dir::Down), ["Kimotoro", "#7", "#3"]);
        assert_eq!(
            by(IncCol::Region, Dir::Up),
            ["#7", "#3", "Kimotoro"],
            "an unknown region is a dash, which comes before the letters, and ties keep their order"
        );
        assert_eq!(by(IncCol::Staging, Dir::Up), ["#3", "#7", "Kimotoro"], "#4, #8, Jita");
        assert_eq!(by(IncCol::Systems, Dir::Down), ["#7", "#3", "Kimotoro"]);
        assert_eq!(by(IncCol::Phase, Dir::Up), ["#7", "#3", "Kimotoro"], "established, mobilizing, withdrawing");
        assert_eq!(by(IncCol::Boss, Dir::Down), ["#7", "#3", "Kimotoro"], "the ones with their boss first, ties as they came");
        assert_eq!(by(IncCol::Influence, Dir::Down), ["#7", "#3", "Kimotoro"]);
        assert_eq!(by(IncCol::Influence, Dir::Up), ["Kimotoro", "#3", "#7"]);
        assert_eq!(inc_counts(&rows), (3, 12, 2));
        assert_eq!(inc_counts(&[]), (0, 0, 0));
        assert!(IncCol::Constellation.words() && IncCol::Region.words() && IncCol::Staging.words() && IncCol::Phase.words());
        assert!(!IncCol::Systems.words() && !IncCol::Boss.words() && !IncCol::Influence.words());
    }

    #[test]
    fn the_status_line_says_what_the_page_is_waiting_for_and_how_old_what_it_has_is() {
        let t0 = 1_000_000;
        let s = |got, of, fetched, error: Option<&str>, quiet| Status { got, of, fetched, error: error.map(String::from), quiet_until: quiet };
        assert_eq!(status_line(&s(0, 2, None, None, None), t0), ("asking ESI…  0 of 2 in".to_string(), Tone::Faint));
        assert_eq!(status_line(&s(1, 2, Some(t0), None, None), t0), ("asking ESI…  1 of 2 in".to_string(), Tone::Faint));
        assert_eq!(status_line(&s(0, 2, None, Some("connection refused"), None), t0), ("connection refused".to_string(), Tone::Bad));
        assert_eq!(status_line(&s(1, 2, Some(t0), Some("timed out"), None), t0), ("1 of 2 in  ·  timed out".to_string(), Tone::Warn));
        assert_eq!(status_line(&s(2, 2, Some(t0 - 190), None, None), t0), ("read 3m 10s ago".to_string(), Tone::Faint));
        assert_eq!(status_line(&s(2, 2, Some(t0 - 5), Some("timed out"), None), t0), ("read 5s ago  ·  last refresh failed".to_string(), Tone::Warn));
        assert_eq!(status_line(&s(2, 2, Some(t0), None, Some(t0 + 95)), t0), ("ESI asked for quiet  ·  1m 35s left".to_string(), Tone::Warn));
        assert_eq!(status_line(&s(2, 2, Some(t0), None, Some(t0)), t0).1, Tone::Faint, "a quiet that has ended is over");
        assert_eq!(status_line(&s(0, 0, None, None, None), t0), ("asking ESI…".to_string(), Tone::Faint));
        let long = "x".repeat(200);
        let (line, _) = status_line(&s(0, 1, None, Some(&long), None), t0);
        assert_eq!((line.chars().count(), line.ends_with('…')), (80, true), "a long reason is cut to a line, and says so");
        let exact = "z".repeat(80);
        assert_eq!(status_line(&s(0, 1, None, Some(&exact), None), t0).0, exact, "one that just fits is left whole");
        assert_eq!(status_line(&s(1, 2, Some(t0), Some(&long), None), t0).0.chars().count(), "1 of 2 in  ·  ".chars().count() + 56);
    }

    #[test]
    fn one_of_a_thing_is_singular_and_none_or_many_are_not() {
        assert_eq!(plural(1, "incursion", "incursions"), "incursion");
        assert_eq!(plural(0, "incursion", "incursions"), "incursions");
        assert_eq!(plural(2, "incursion", "incursions"), "incursions");
    }

    #[test]
    fn a_page_counts_the_routes_that_came_takes_the_oldest_and_the_first_trouble() {
        let st = status_of(&[(Some(30), None), (None, Some("boom")), (Some(10), Some("later"))], Some(99));
        assert_eq!(st, Status { got: 2, of: 3, fetched: Some(10), error: Some("boom".into()), quiet_until: Some(99) });
        assert_eq!(status_of(&[], None), Status::default());
        assert_eq!(status_of(&[(None, None)], None), Status { got: 0, of: 1, ..Status::default() });
    }

    #[test]
    fn a_table_with_nothing_to_show_says_why() {
        assert_eq!(missing(None), ("asking ESI…".to_string(), false));
        assert_eq!(missing(Some("no answer from ESI: boom")), ("no answer from ESI: boom".to_string(), true));
        let (line, bad) = missing(Some(&"y".repeat(300)));
        assert_eq!((line.chars().count(), bad), (120, true));
        assert!(line.ends_with('…'));
        assert_eq!(cut("abc", 3), "abc");
        assert_eq!(cut("abcd", 3), "ab…");
        assert_eq!(cut("", 0), "");
    }
}
