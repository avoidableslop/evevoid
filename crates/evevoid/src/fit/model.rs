//! What the fittings desk reads and says, with no window and no clock: a fit pasted in EFT is read and worked out by `evo-fit` (eve's own
//! engine, replayed), and this turns what comes back into the words and figures the page shows, and orders the weapon table.
//!
//! The figures are the ship's own: skills all at level V, an even damage profile (a quarter each of em, thermal, kinetic and explosive),
//! the capacitor run for two hours of fighting, and no target, so damage is the module's stated damage with no range, tracking or
//! resist applied. Drones, fighters, implants and boosters count; command bursts, fleet boosts and projected effects do not.

use evo_core::format::{dur_long, isk, num, to_fixed};
use evo_fit::fit::header;
use evo_fit::stats::WeaponStat;
use evo_fit::{FitDb, Metrics, ParsedFit, Stats, analyse_default, parse_fit};
use evo_intel::js;

use crate::grid::{Dir, Order, arrange, cmp_num, cmp_text};

/// how a figure reads: plain, a good sign, a warning, a bad sign, or the page's accent
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Accent,
    Good,
    Warn,
    Bad,
}

/// a label and its value
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub label: &'static str,
    pub value: String,
    pub tone: Tone,
}

/// a resource and how much of it a fit uses: `text` is what is written on the bar, `over` whether the fit asks for more than the hull has
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub label: &'static str,
    pub used: f64,
    pub total: f64,
    pub text: String,
    pub over: bool,
}

/// one layer of the defence: its hit points, how much of each kind of damage it turns away, and what it is worth against the profile
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: &'static str,
    pub hp: String,
    pub ehp: String,
    /// the share of em, thermal, kinetic and explosive damage turned away, 0 to 1
    pub resist: [f32; 4],
}

/// a tile above the tables
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub label: &'static str,
    pub value: String,
    pub sub: String,
    pub tone: Tone,
}

/// a row of the weapon table
#[derive(Clone, Debug, PartialEq)]
pub struct Weapon {
    pub name: String,
    pub charge: String,
    pub count: f64,
    pub dps: f64,
    pub volley: f64,
    pub sustained: f64,
    /// optimal range in metres, and the falloff beyond it
    pub opt: f64,
    pub fall: f64,
    /// a module that is on, a drone that is out
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub ship: String,
    pub class: String,
    pub name: String,
    pub counts: String,
    pub unknown: Vec<String>,
    pub tiles: [Tile; 4],
    pub bars: Vec<Bar>,
    pub layers: Vec<Layer>,
    pub defence: Vec<Line>,
    pub capacitor: Vec<Line>,
    pub navigation: Vec<Line>,
    pub targeting: Vec<Line>,
    pub weapons: Vec<Weapon>,
    /// the small print under the weapon table
    pub totals: String,
}

/// what the page says before anything is pasted
pub const HINT: &str = "paste a fit in EFT form (the game's copy of a fitting, or any fitting tool's export): [Ship, fit name], then its modules, \
drones and cargo. Skills are all at level V, damage is against an even profile and no target.";

// ---- words and figures ---------------------------------------------------------------------------------------------------------------

/// a distance in metres, as `850 m` or `12.5 km`
pub fn dist(m: f64) -> String {
    if !m.is_finite() {
        return "—".into();
    }
    if m.abs() >= 1000.0 { format!("{} km", to_fixed(m / 1000.0, if m.abs() >= 100_000.0 { 0 } else { 1 })) } else { format!("{} m", to_fixed(m, 0)) }
}

/// a figure the way a table prints it: one decimal under ten, whole under a thousand, `12.3K` and `1.2M` above
pub fn big(x: f64) -> String {
    if !x.is_finite() {
        return "—".into();
    }
    let a = x.abs();
    if a < 10.0 {
        to_fixed(x, 1)
    } else if a < 1000.0 {
        to_fixed(x, 0)
    } else {
        isk(Some(x), 1)
    }
}

/// a figure to `digits` decimals, whole with thousands separators from a thousand up
pub fn amount(x: f64, digits: usize) -> String {
    if !x.is_finite() {
        return "—".into();
    }
    if x.abs() >= 1000.0 { num(Some(x.round())) } else { to_fixed(x, digits) }
}

fn whole(x: f64) -> String {
    num(Some(x.round()))
}

fn secs(x: f64) -> String {
    if x.is_finite() { format!("{} s", amount(x, 1)) } else { "—".into() }
}

fn plain(label: &'static str, value: impl Into<String>) -> Line {
    Line { label, value: value.into(), tone: Tone::Plain }
}

fn pct(x: f64) -> String {
    format!("{}%", to_fixed(x, 0))
}

// ---- reading a paste -----------------------------------------------------------------------------------------------------------------

/// why a paste made no fit: the words for the page
pub fn why_not(text: &str) -> String {
    if text.trim().is_empty() {
        return HINT.into();
    }
    let t = text.trim_start_matches(js::is_space);
    match header(js::lines(t)[0]) {
        None => "that is not an EFT fit: its first line must read [Ship, fit name]".into(),
        Some((ship, _)) => format!("{ship:?} is not a ship the game's data knows"),
    }
}

/// what a fit holds, in a line: `9 modules  ·  2 drones  ·  1 implant  ·  3 in cargo, not counted`
fn counts(parsed: &ParsedFit) -> String {
    let many = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let drones: f64 = parsed.input.drones.iter().map(|d| d.count * d.squads.unwrap_or(1.0)).sum();
    let mut v = vec![many(parsed.input.modules.len(), "module")];
    if drones > 0.0 {
        v.push(format!("{} drone{}", whole(drones), if drones == 1.0 { "" } else { "s" }));
    }
    if !parsed.input.implants.is_empty() {
        v.push(many(parsed.input.implants.len(), "implant"));
    }
    if !parsed.cargo.is_empty() {
        v.push(format!("{} in cargo, not counted", parsed.cargo.len()));
    }
    v.join("  ·  ")
}

/// read a paste and work the fit out
pub fn read(text: &str) -> Result<Report, String> {
    let db = FitDb::get();
    let parsed = parse_fit(db, text).ok_or_else(|| why_not(text))?;
    let a = analyse_default(db, &parsed.input);
    let (s, m) = (&a.stats, &a.m);
    let weapons = group(s.off.weapons.iter().map(weapon));
    let counts = counts(&parsed);
    Ok(Report {
        ship: db.name(parsed.input.ship),
        class: db.type_(parsed.input.ship).map_or(String::new(), |t| db.group_name(t.1).to_string()),
        name: parsed.name,
        counts,
        unknown: parsed.unknown,
        tiles: tiles(s, m, &a.cap),
        bars: bars(s),
        layers: layers(s),
        defence: defence(s),
        capacitor: capacitor(s, &a.cap),
        navigation: navigation(s),
        targeting: targeting(s),
        totals: totals(m),
        weapons,
    })
}

/// modules of one kind loaded with one charge, in one state, are one row: three guns are `x3`
fn group(all: impl Iterator<Item = Weapon>) -> Vec<Weapon> {
    let mut rows: Vec<Weapon> = vec![];
    for w in all {
        match rows.iter_mut().find(|r| r.name == w.name && r.charge == w.charge && r.active == w.active) {
            Some(r) => {
                r.count += w.count;
                r.dps += w.dps;
                r.volley += w.volley;
                r.sustained += w.sustained;
            }
            None => rows.push(w),
        }
    }
    rows
}

fn weapon(w: &WeaponStat) -> Weapon {
    Weapon {
        name: w.name.clone(),
        charge: w.charge.clone(),
        count: w.count,
        dps: w.dps,
        volley: w.volley,
        sustained: w.sustained,
        opt: if w.opt.is_finite() { w.opt } else { 0.0 },
        fall: w.fall,
        active: w.active,
    }
}

fn totals(m: &Metrics) -> String {
    format!(
        "total {} dps  ·  volley {}  ·  sustained {} with reloads  ·  the module's own damage: no range, tracking or target resists applied",
        big(m.dps),
        big(m.volley),
        big(m.sustained)
    )
}

fn tiles(s: &Stats, m: &Metrics, cap: &evo_fit::capsim::CapResult) -> [Tile; 4] {
    let (shield, armor, hull) = (&s.def.shield, &s.def.armor, &s.def.hull);
    let ehp_sub = {
        let part = |name: &str, l: &evo_fit::stats::Layer| if l.hp > 0.0 { Some(format!("{name} {}", big(l.ehp))) } else { None };
        [part("sh", shield), part("ar", armor), part("hu", hull)].into_iter().flatten().collect::<Vec<_>>().join("  ·  ")
    };
    let speed_sub = match &s.nav.prop {
        Some(_) => format!("{} m/s prop  ·  align {}", whole(s.nav.speed_prop), secs(s.nav.align_prop)),
        None => format!("aligns in {}", secs(s.nav.align)),
    };
    let (cap_value, cap_sub, cap_tone) = if cap.stable {
        ("stable".to_string(), format!("holds {} of {} GJ", pct(cap.pct), whole(s.cap.capacity)), Tone::Good)
    } else {
        (cap.lasts.map_or("—".to_string(), dur_long), format!("runs dry  ·  {} GJ", whole(s.cap.capacity)), Tone::Warn)
    };
    [
        Tile { label: "dps", value: big(m.dps), sub: format!("volley {}  ·  sustained {}", big(m.volley), big(m.sustained)), tone: Tone::Accent },
        Tile { label: "effective hp", value: big(m.ehp), sub: ehp_sub, tone: Tone::Good },
        Tile { label: "speed", value: format!("{} m/s", whole(m.speed)), sub: speed_sub, tone: Tone::Plain },
        Tile { label: "capacitor", value: cap_value, sub: cap_sub, tone: cap_tone },
    ]
}

/// one resource of a fit: nothing is drawn for what neither the hull offers nor the fit asks for
fn bar(label: &'static str, (used, total): (f64, f64), unit: &str, digits: usize) -> Option<Bar> {
    if total <= 0.0 && used <= 0.0 {
        return None;
    }
    Some(Bar { label, used, total, text: format!("{} / {}{}", amount(used, digits), amount(total, digits), unit), over: used > total + 1e-9 })
}

fn bars(s: &Stats) -> Vec<Bar> {
    let r = &s.res;
    let mut out = vec![];
    let mut add = |label: &'static str, pair: (f64, f64), unit: &str, digits: usize| out.extend(bar(label, pair, unit, digits));
    add("cpu", r.cpu, " tf", 1);
    add("powergrid", r.pg, " MW", 1);
    add("calibration", r.cal, "", 0);
    add("drone bandwidth", r.bw, " Mbit/s", 0);
    add("drone bay", r.bay, " m3", 0);
    add("high slots", r.slots.high, "", 0);
    add("mid slots", r.slots.mid, "", 0);
    add("low slots", r.slots.low, "", 0);
    add("rig slots", r.slots.rig, "", 0);
    add("subsystems", r.slots.sub, "", 0);
    add("turrets", r.turrets, "", 0);
    add("launchers", r.launchers, "", 0);
    add("fighter tubes", r.fighters.tubes, "", 0);
    add("light squadrons", r.fighters.light, "", 0);
    add("support squadrons", r.fighters.support, "", 0);
    add("heavy squadrons", r.fighters.heavy, "", 0);
    add("fighter bay", r.fighters.bay, " m3", 0);
    out
}

fn layers(s: &Stats) -> Vec<Layer> {
    [("shield", &s.def.shield), ("armor", &s.def.armor), ("hull", &s.def.hull)]
        .into_iter()
        .map(|(name, l)| Layer {
            name,
            hp: big(l.hp),
            ehp: big(l.ehp),
            resist: [1.0 - l.res.em as f32, 1.0 - l.res.therm as f32, 1.0 - l.res.kin as f32, 1.0 - l.res.expl as f32],
        })
        .collect()
}

/// the repairs, in hit points a second, of the modules that are running, and what the shield gives back by itself
fn defence(s: &Stats) -> Vec<Line> {
    let d = &s.def;
    let mut out = vec![];
    let mut rep = |name: &'static str, v: f64| {
        if v > 0.0 {
            out.push(Line { label: name, value: format!("{} hp/s", big(v)), tone: Tone::Good });
        }
    };
    rep("shield boost", d.rep_shield);
    rep("armor repair", d.rep_armor);
    rep("hull repair", d.rep_hull);
    if d.shield_regen_peak > 0.0 {
        out.push(plain("shield regen, peak", format!("{} hp/s", big(d.shield_regen_peak))));
        out.push(plain("shield regen to 25%", format!("{} hp/s on average", big(d.shield_regen_avg25))));
    }
    if out.is_empty() {
        out.push(plain("repairs", "none running"));
    }
    out
}

fn capacitor(s: &Stats, cap: &evo_fit::capsim::CapResult) -> Vec<Line> {
    let c = &s.cap;
    let mut out = vec![
        plain("capacity", format!("{} GJ", whole(c.capacity))),
        plain("recharge time", secs(c.recharge_t)),
        plain("peak recharge", format!("{} GJ/s", to_fixed(c.peak_regen, 1))),
        plain("drawn", format!("{} GJ/s by what is running", to_fixed(c.use_, 1))),
    ];
    out.push(if cap.stable {
        Line { label: "result", value: format!("stable, holding {}", pct(cap.pct)), tone: Tone::Good }
    } else {
        let lasts = cap.lasts.map_or("—".to_string(), dur_long);
        let empty = cap.empty_at.map_or(String::new(), |t| format!(", empty at {}", dur_long(t)));
        Line { label: "result", value: format!("not stable: lasts {lasts}{empty}"), tone: Tone::Warn }
    });
    out
}

fn navigation(s: &Stats) -> Vec<Line> {
    let n = &s.nav;
    let mut out = vec![
        plain("max speed", format!("{} m/s", whole(n.speed))),
        plain("align time", secs(n.align)),
        plain("signature", format!("{} m", whole(n.sig))),
        plain("mass", format!("{} kg", big(n.mass))),
        plain("warp speed", format!("{} AU/s", to_fixed(n.warp, 2))),
    ];
    if let Some(p) = &n.prop {
        out.insert(1, Line { label: "with propulsion", value: format!("{} m/s  ·  {}", whole(n.speed_prop), p), tone: Tone::Accent });
        out.insert(3, plain("aligns, propulsion on", secs(n.align_prop)));
        let at = out.iter().position(|l| l.label == "signature").map_or(out.len(), |i| i + 1);
        out.insert(at, plain("signature, propulsion on", format!("{} m", whole(n.sig_prop))));
    }
    if n.max_warp_dist > 0.0 {
        out.push(plain("warp range", format!("{} AU on a full capacitor", amount(n.max_warp_dist, 1))));
    }
    out
}

fn targeting(s: &Stats) -> Vec<Line> {
    let t = &s.tgt;
    let mut out = vec![
        plain("target range", dist(t.range)),
        plain("scan resolution", format!("{} mm", whole(t.scan_res))),
        plain("locked targets", whole(t.locks)),
        plain("sensor", format!("{} {}", t.sensor.0.word(), to_fixed(t.sensor.1, 1))),
        plain("locks a 100 m target in", secs(t.lock_time(100.0))),
        plain("locks a 400 m target in", secs(t.lock_time(400.0))),
    ];
    if let Some(p) = t.probe_size {
        out.push(plain("probe size", to_fixed(p, 2)));
    }
    out
}

/// how many resources a fit asks for more of than the hull has, by name (for the line above the bars)
pub fn over(bars: &[Bar]) -> Vec<&'static str> {
    bars.iter().filter(|b| b.over).map(|b| b.label).collect()
}

// ---- the weapon table ----------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponCol {
    Name,
    Charge,
    Count,
    Dps,
    Volley,
    Sustained,
    Range,
}

impl WeaponCol {
    /// whether the column sorts as words (A to Z first) or as numbers (most first)
    pub fn words(self) -> bool {
        matches!(self, WeaponCol::Name | WeaponCol::Charge)
    }
}

/// the table starts with the weapons that do the most
pub fn start_order() -> Order<WeaponCol> {
    Order(Some((WeaponCol::Dps, Dir::Down)))
}

pub fn weapon_order(rows: &[Weapon], o: Order<WeaponCol>) -> Vec<usize> {
    let Some((col, dir)) = o.0 else { return (0..rows.len()).collect() };
    arrange(rows, |a, b| match col {
        WeaponCol::Name => cmp_text(Some(&a.name), Some(&b.name), dir),
        WeaponCol::Charge => cmp_text((!a.charge.is_empty()).then_some(a.charge.as_str()), (!b.charge.is_empty()).then_some(b.charge.as_str()), dir),
        WeaponCol::Count => cmp_num(Some(a.count), Some(b.count), dir),
        WeaponCol::Dps => cmp_num(Some(a.dps), Some(b.dps), dir),
        WeaponCol::Volley => cmp_num(Some(a.volley), Some(b.volley), dir),
        WeaponCol::Sustained => cmp_num(Some(a.sustained), Some(b.sustained), dir),
        WeaponCol::Range => cmp_num(Some(a.opt), Some(b.opt), dir),
    })
}

/// a weapon's reach as one cell: its optimal, and the falloff past it when it has one
pub fn reach(w: &Weapon) -> String {
    match (w.opt > 0.0, w.fall > 0.0) {
        (true, true) => format!("{} + {}", dist(w.opt), dist(w.fall)),
        (true, false) => dist(w.opt),
        _ => "-".into(),
    }
}

/// a weapon's count as the table writes it: `x3`, nothing for one
pub fn times(w: &Weapon) -> String {
    if w.count > 1.0 { format!("x{}", whole(w.count)) } else { String::new() }
}

// ---- examples ------------------------------------------------------------------------------------------------------------------------

/// fits to try, written the way the game copies one: a frigate that brawls, a missile cruiser that tanks on its shield, a battleship that
/// tanks on its armor and lets sentries do the damage
pub const EXAMPLES: [&str; 3] = [
    "[Rifter, brawler]\nDamage Control II\nGyrostabilizer II\nSmall Armor Repairer II\n\n1MN Afterburner II\nWarp Scrambler II\n\n\
200mm AutoCannon II, Republic Fleet EMP S\n200mm AutoCannon II, Republic Fleet EMP S\n200mm AutoCannon II, Republic Fleet EMP S\n\n\
Small Trimark Armor Pump I",
    "[Drake, shield tank]\nDamage Control II\nBallistic Control System II\nBallistic Control System II\n\nLarge Shield Extender II\n\
Multispectrum Shield Hardener II\nMultispectrum Shield Hardener II\nWarp Scrambler II\n50MN Microwarpdrive II\n\n\
Heavy Missile Launcher II, Scourge Heavy Missile\nHeavy Missile Launcher II, Scourge Heavy Missile\nHeavy Missile Launcher II, Scourge Heavy Missile\n\
Heavy Missile Launcher II, Scourge Heavy Missile\nHeavy Missile Launcher II, Scourge Heavy Missile\nHeavy Missile Launcher II, Scourge Heavy Missile\n\n\
Medium Core Defense Field Extender I\nMedium Core Defense Field Extender I\nMedium Core Defense Field Extender I\n\nHammerhead II x2",
    "[Dominix, sentries]\nReactive Armor Hardener\nReactive Armor Hardener\nLarge Armor Repairer II\nDrone Damage Amplifier II\n\n\
Medium Capacitor Booster II, Cap Booster 400\nWarp Scrambler II\n\n\n\nGarde II x2\nOgre II x3",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn read_ok(text: &str) -> Report {
        read(text).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn every_example_is_a_fit_the_game_knows_whole() {
        for (i, e) in EXAMPLES.iter().enumerate() {
            let r = read_ok(e);
            assert!(r.unknown.is_empty(), "example {i} names something unknown: {:?}", r.unknown);
            assert!(r.tiles[0].value != "0", "example {i} does damage");
        }
    }

    #[test]
    fn a_paste_that_is_no_fit_says_why() {
        assert_eq!(read("").unwrap_err(), HINT);
        assert_eq!(read("  \n ").unwrap_err(), HINT);
        assert!(read("Rifter\nDamage Control II").unwrap_err().contains("first line must read [Ship, fit name]"));
        assert!(read("[Tritanium, x]").unwrap_err().contains("\"Tritanium\" is not a ship the game's data knows"));
        assert!(read("[Not A Ship, x]").unwrap_err().contains("\"Not A Ship\" is not a ship"));
    }

    #[test]
    fn a_fit_is_named_and_counted() {
        let r = read_ok(EXAMPLES[0]);
        assert_eq!((r.ship.as_str(), r.class.as_str(), r.name.as_str()), ("Rifter", "Frigate", "brawler"));
        assert_eq!(r.counts, "9 modules");
        let r = read_ok(EXAMPLES[1]);
        assert_eq!(r.counts, "17 modules  ·  2 drones");
        // four racks and then a spare: the spare is cargo, and is not worked into the fit
        let r = read_ok("[Rifter, x]\nDamage Control II\n\n1MN Afterburner II\n\n200mm AutoCannon II\n\nSmall Trimark Armor Pump I\n\nDamage Control II x2");
        assert_eq!(r.counts, "4 modules  ·  1 in cargo, not counted");
    }

    #[test]
    fn what_the_game_does_not_know_is_listed_and_the_rest_still_works() {
        let r = read_ok("[Rifter, x]\nDamage Control II\nSuper Imaginary Module\n200mm AutoCannon II, Nope Ammo");
        assert_eq!(r.unknown, ["Super Imaginary Module", "Nope Ammo"]);
        assert_eq!(r.weapons.len(), 1);
    }

    #[test]
    fn the_numbers_are_the_engines() {
        // a Rifter with three autocannons and a microwarpdrive, worked by eve's own engine (tests/parity.rs holds the proof for hundreds)
        let r = read_ok(EXAMPLES[0]);
        let db = FitDb::get();
        let parsed = parse_fit(db, EXAMPLES[0]).unwrap();
        let a = analyse_default(db, &parsed.input);
        assert_eq!(r.tiles[0].value, big(a.m.dps));
        assert_eq!(r.tiles[1].value, big(a.m.ehp));
        assert_eq!(r.weapons.len(), 1, "three of one gun are one row");
        assert_eq!(r.weapons[0].count, 3.0);
        assert_eq!(times(&r.weapons[0]), "x3");
        assert!(r.weapons[0].dps > 0.0 && r.weapons[0].volley > r.weapons[0].dps);
        assert_eq!(r.layers.len(), 3);
        assert!(r.layers[1].resist.iter().all(|x| (0.0..=1.0).contains(x)), "{:?}", r.layers[1]);
    }

    #[test]
    fn a_fit_that_asks_for_more_than_the_hull_has_is_over() {
        let r = read_ok("[Rifter, too much]\nHeavy Pulse Laser II\nHeavy Pulse Laser II\nHeavy Pulse Laser II\nHeavy Pulse Laser II");
        let over = over(&r.bars);
        assert!(over.contains(&"powergrid") || over.contains(&"cpu"), "{over:?}");
        let ok = read_ok(EXAMPLES[0]);
        assert!(self::over(&ok.bars).is_empty(), "{:?}", self::over(&ok.bars));
    }

    #[test]
    fn a_capacitor_that_cannot_hold_says_how_long_it_lasts_and_one_that_can_says_so() {
        let r = read_ok(EXAMPLES[0]);
        let (tile, result) = (&r.tiles[3], r.capacitor.iter().find(|l| l.label == "result").unwrap());
        assert!(tile.value.ends_with('s') && tile.value != "stable", "{tile:?}");
        assert!(result.value.starts_with("not stable: lasts ") && result.tone == Tone::Warn, "{result:?}");
        let r = read_ok(EXAMPLES[2]);
        let (tile, result) = (&r.tiles[3], r.capacitor.iter().find(|l| l.label == "result").unwrap());
        assert_eq!((tile.value.as_str(), tile.tone), ("stable", Tone::Good));
        assert!(result.value.starts_with("stable, holding ") && result.tone == Tone::Good, "{result:?}");
    }

    #[test]
    fn distances_and_figures_read_as_the_web_writes_them() {
        assert_eq!(dist(850.0), "850 m");
        assert_eq!(dist(12_500.0), "12.5 km");
        assert_eq!(dist(250_000.0), "250 km");
        assert_eq!(dist(f64::INFINITY), "—");
        assert_eq!(big(812.0), "812");
        assert_eq!(big(46.08), "46");
        assert_eq!(big(3.45), "3.5");
        assert_eq!(amount(1104.55, 1), "1,105");
        assert_eq!(amount(98.76, 1), "98.8");
        assert_eq!(amount(625_000.0, 1), "625,000");
        assert_eq!(big(12_345.0), "12.3K");
        assert_eq!(big(1_234_567.0), "1.2M");
    }

    #[test]
    fn the_weapon_table_orders_by_a_column_and_lets_an_unnamed_charge_sink() {
        let w = |name: &str, charge: &str, dps: f64, opt: f64| Weapon {
            name: name.into(),
            charge: charge.into(),
            count: 1.0,
            dps,
            volley: dps * 2.0,
            sustained: dps,
            opt,
            fall: 0.0,
            active: true,
        };
        let rows = [w("b gun", "", 10.0, 1000.0), w("A gun", "x ammo", 30.0, 500.0), w("c gun", "a ammo", 20.0, 0.0)];
        assert_eq!(weapon_order(&rows, start_order()), [1, 2, 0], "most damage first");
        assert_eq!(weapon_order(&rows, Order(Some((WeaponCol::Name, Dir::Up)))), [1, 0, 2], "A to Z without regard to case");
        assert_eq!(weapon_order(&rows, Order(Some((WeaponCol::Charge, Dir::Up)))), [2, 1, 0], "no charge sinks");
        assert_eq!(weapon_order(&rows, Order(Some((WeaponCol::Charge, Dir::Down)))), [1, 2, 0], "whichever way it runs");
        assert_eq!(weapon_order(&rows, Order(Some((WeaponCol::Range, Dir::Down)))), [0, 1, 2]);
        assert_eq!(weapon_order(&rows, Order(None)), [0, 1, 2]);
        assert_eq!(reach(&rows[0]), "1.0 km");
        assert_eq!(reach(&rows[2]), "-");
        assert_eq!(reach(&Weapon { fall: 8000.0, ..rows[0].clone() }), "1.0 km + 8.0 km");
        assert_eq!(times(&rows[0]), "");
    }

    fn labels(lines: &[Line]) -> Vec<&'static str> {
        lines.iter().map(|l| l.label).collect()
    }

    /// a type that is no hull (a probe): no shield, no armor, no warp, which a ship of the game never lacks
    const PROBE: u32 = 18626;

    #[test]
    fn figures_change_their_look_exactly_at_ten_a_thousand_and_a_hundred_thousand() {
        assert_eq!(big(9.96), "10.0");
        assert_eq!(big(10.0), "10");
        assert_eq!(big(10.4), "10");
        assert_eq!(big(999.4), "999");
        assert_eq!(big(1000.0), "1.0K");
        assert_eq!(big(-9.5), "-9.5");
        assert_eq!(big(-500.0), "-500");
        assert_eq!(big(-12_345.0), "-12.3K");
        assert_eq!(big(f64::NAN), "—");
        assert_eq!(amount(999.94, 1), "999.9");
        assert_eq!(amount(1000.0, 1), "1,000");
        assert_eq!(amount(1000.4, 1), "1,000");
        assert_eq!(amount(-1500.0, 1), "-1,500");
        assert_eq!(amount(f64::INFINITY, 1), "—");
        assert_eq!(dist(999.0), "999 m");
        assert_eq!(dist(1000.0), "1.0 km");
        assert_eq!(dist(99_999.0), "100.0 km");
        assert_eq!(dist(100_000.0), "100 km");
        assert_eq!(dist(-1500.0), "-1.5 km");
        assert_eq!(secs(12.34), "12.3 s");
        assert_eq!(secs(f64::INFINITY), "—");
        assert_eq!(pct(99.6), "100%");
    }

    #[test]
    fn what_a_fit_holds_is_counted_in_the_right_number() {
        let db = FitDb::get();
        let mut p = parse_fit(db, "[Rifter, x]\nDamage Control II").unwrap();
        assert_eq!(counts(&p), "1 module");
        p.input.modules.push(p.input.modules[0].clone());
        assert_eq!(counts(&p), "2 modules");
        p.input.drones = vec![evo_fit::DroneIn { type_id: 1, count: 1.0, active: true, squads: None }];
        assert_eq!(counts(&p), "2 modules  ·  1 drone");
        p.input.drones[0].count = 3.0;
        p.input.drones[0].squads = Some(2.0);
        assert_eq!(counts(&p), "2 modules  ·  6 drones", "squadrons of fighters multiply");
        p.input.drones[0].count = 0.0;
        assert_eq!(counts(&p), "2 modules");
        p.input.implants = vec![1];
        assert_eq!(counts(&p), "2 modules  ·  1 implant");
        p.input.implants = vec![1, 2];
        p.cargo = vec![(1, 5.0), (2, 1.0), (3, 1.0)];
        assert_eq!(counts(&p), "2 modules  ·  2 implants  ·  3 in cargo, not counted");
    }

    #[test]
    fn a_resource_bar_is_drawn_for_what_is_offered_or_asked_and_is_over_only_past_the_total() {
        assert_eq!(bar("cpu", (0.0, 0.0), " tf", 1), None);
        let b = bar("cpu", (5.0, 0.0), " tf", 1).expect("a fit asking for what the hull lacks is drawn");
        assert!(b.over);
        let b = bar("cpu", (0.0, 5.0), " tf", 1).expect("a hull offering what the fit leaves unused is drawn");
        assert!(!b.over);
        assert_eq!(b.text, "0.0 / 5.0 tf");
        let b = bar("slots", (5.0, 5.0), "", 0).unwrap();
        assert!(!b.over, "using all of it is not over");
        assert_eq!(b.text, "5 / 5");
        assert!(!bar("slots", (5.0 + 1e-10, 5.0), "", 0).unwrap().over);
        assert!(bar("slots", (5.001, 5.0), "", 0).unwrap().over);
        assert_eq!(bar("cpu", (1104.55, 1500.0), " tf", 1).unwrap().text, "1,105 / 1,500 tf");
    }

    #[test]
    fn the_lines_of_a_ship_come_in_the_same_order_with_and_without_propulsion() {
        let db = FitDb::get();
        let analysed = |text: &str| analyse_default(db, &parse_fit(db, text).unwrap().input);
        let with = analysed(EXAMPLES[0]);
        assert_eq!(
            labels(&navigation(&with.stats)),
            [
                "max speed",
                "with propulsion",
                "align time",
                "aligns, propulsion on",
                "signature",
                "signature, propulsion on",
                "mass",
                "warp speed",
                "warp range"
            ]
        );
        assert!(tiles(&with.stats, &with.m, &with.cap)[2].sub.starts_with(&format!("{} m/s prop  ·  align ", whole(with.stats.nav.speed_prop))));
        let bare = analysed("[Rifter, x]\nDamage Control II");
        assert_eq!(labels(&navigation(&bare.stats)), ["max speed", "align time", "signature", "mass", "warp speed", "warp range"]);
        assert!(tiles(&bare.stats, &bare.m, &bare.cap)[2].sub.starts_with("aligns in "));
        let probe = analyse_default(db, &evo_fit::FitInput::new(PROBE));
        assert!(!labels(&navigation(&probe.stats)).contains(&"warp range"), "no warp, no range to say");
    }

    #[test]
    fn the_repairs_that_run_are_listed_and_a_ship_that_repairs_nothing_says_so() {
        let db = FitDb::get();
        let analysed = |text: &str| analyse_default(db, &parse_fit(db, text).unwrap().input);
        let armor = analysed(EXAMPLES[0]);
        assert_eq!(labels(&defence(&armor.stats)), ["armor repair", "shield regen, peak", "shield regen to 25%"]);
        let bare = analysed("[Rifter, x]\nDamage Control II");
        assert_eq!(labels(&defence(&bare.stats)), ["shield regen, peak", "shield regen to 25%"]);
        let boosted = analysed("[Drake, x]\nDamage Control II\n\nLarge Shield Booster II");
        assert_eq!(labels(&defence(&boosted.stats)), ["shield boost", "shield regen, peak", "shield regen to 25%"]);
        let probe = analyse_default(db, &evo_fit::FitInput::new(PROBE));
        let d = defence(&probe.stats);
        assert_eq!((labels(&d), d[0].value.as_str()), (vec!["repairs"], "none running"));
        // a layer the hull lacks is left out of the effective hit points
        let sub = &tiles(&probe.stats, &probe.m, &probe.cap)[1].sub;
        assert!(sub.starts_with("hu ") && !sub.contains("sh ") && !sub.contains("ar "), "{sub}");
        let full = tiles(&armor.stats, &armor.m, &armor.cap);
        assert!(full[1].sub.starts_with("sh ") && full[1].sub.contains("  ·  ar ") && full[1].sub.contains("  ·  hu "), "{}", full[1].sub);
    }

    #[test]
    fn targeting_says_how_long_a_lock_takes_on_two_sizes_of_target() {
        let db = FitDb::get();
        let a = analyse_default(db, &parse_fit(db, EXAMPLES[0]).unwrap().input);
        let t = &a.stats.tgt;
        let lines = targeting(&a.stats);
        let value = |label: &str| lines.iter().find(|l| l.label == label).unwrap().value.clone();
        assert_eq!(value("locks a 100 m target in"), secs(t.lock_time(100.0)));
        assert_eq!(value("locks a 400 m target in"), secs(t.lock_time(400.0)));
        assert_ne!(value("locks a 100 m target in"), value("locks a 400 m target in"));
        assert_eq!(value("target range"), dist(t.range));
    }
}
