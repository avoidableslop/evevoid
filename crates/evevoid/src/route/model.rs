//! What the route desk reads and says, with no window and no clock: the names typed are resolved on the map, the gate path or the cyno
//! chain is worked out by `evo-route` (eve's own planner, replayed), and this turns what comes back into the words and figures the page
//! shows.
//!
//! A gate path is the fewest jumps, or, preferring safety, the way that keeps out of low and null security unless leaving it saves a great
//! deal; waypoints (up to three) make a chain of such paths. A jump chain is the capital jump-drive planner: the skills and the hull give
//! the range and the fuel, each jump goes to the system in range that leaves the least distance, and fatigue builds as the jumps go.
//! Nothing here asks the network: the map is baked in.

use evo_core::format::{num, to_fixed};
use evo_intel::js;
use evo_route::gate::Mode;
use evo_route::jump::{HULLS, Opts, Plan};
use evo_route::{Galaxy, Sys};
use evo_sde::Sde;
use evo_war::{Band, sec_band, sec_str};

/// how the way is planned
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Shortest,
    Safe,
    Jump,
}

impl How {
    pub const ALL: [How; 3] = [How::Shortest, How::Safe, How::Jump];

    pub fn word(self) -> &'static str {
        match self {
            How::Shortest => "shortest",
            How::Safe => "prefer safe",
            How::Jump => "jump drive",
        }
    }

    fn mode(self) -> Option<Mode> {
        match self {
            How::Shortest => Some(Mode::Shortest),
            How::Safe => Some(Mode::Secure),
            How::Jump => None,
        }
    }
}

/// at most this many stops are named between the two ends
pub const MAX_VIA: usize = 3;

/// everything a plan is asked
#[derive(Clone, Debug, PartialEq)]
pub struct Query {
    pub from: String,
    pub to: String,
    pub via: Vec<String>,
    pub how: How,
    /// which of the five hull classes
    pub hull: usize,
    /// the skill levels 0 to 5
    pub jdc: u8,
    pub jfc: u8,
    /// isotopes burnt for each light-year at Jump Fuel Conservation 0, before the hull's own bonus
    pub iso_per_ly: f64,
    /// keep the stops of a chain out of high security
    pub avoid_hs: bool,
}

/// the hull a page opens with: black ops
pub const START_HULL: usize = 3;

impl Query {
    pub fn new(from: &str, to: &str) -> Query {
        Query {
            from: from.to_string(),
            to: to.to_string(),
            via: Vec::new(),
            how: How::Shortest,
            hull: START_HULL,
            jdc: 5,
            jfc: 5,
            iso_per_ly: HULLS[START_HULL].iso_per_ly,
            avoid_hs: false,
        }
    }
}

/// the waypoints as typed: a comma or a new line parts them, white space is trimmed, empty ones dropped, and only the first three count
pub fn parse_via(s: &str) -> Vec<String> {
    s.split([',', '\n']).map(js::trim).filter(|x| !x.is_empty()).take(MAX_VIA).map(String::from).collect()
}

/// what follows `ROUTE` on the command line: the first word is where from, and all the rest, as one name, where to. A comma parts them
/// as a space does.
pub fn split_command(arg: &str) -> (String, String) {
    let mut words = arg.split(|c: char| c == ',' || js::is_space(c)).filter(|w| !w.is_empty());
    let from = words.next().unwrap_or("").to_string();
    (from, words.collect::<Vec<_>>().join(" "))
}

// ---- what a typed name is --------------------------------------------------------------------------------------------------------------

/// what a name typed in a box turns out to mean
#[derive(Clone, Debug, PartialEq)]
pub enum Seen {
    Blank,
    Is {
        system: usize,
    },
    /// the start of more than one name: some of them
    Many(Vec<usize>),
    Nobody,
}

pub fn seen(g: &Galaxy, q: &str) -> Seen {
    if js::trim(q).is_empty() {
        return Seen::Blank;
    }
    if let Some(system) = g.resolve(q) {
        return Seen::Is { system };
    }
    match g.starting(q, 6) {
        m if m.len() >= 2 => Seen::Many(m),
        _ => Seen::Nobody,
    }
}

fn describe(g: &Galaxy, sde: &Sde, i: usize) -> String {
    let s = g.system(i);
    format!("{} · {} · {}", s.name, sec_str(s.sec), region_name(sde, s))
}

fn region_name(sde: &Sde, s: &Sys) -> String {
    sde.region(s.region).map_or_else(|| "unknown".to_string(), |r| r.name.to_string())
}

/// the words for a name that means nothing, or too much
pub fn trouble(g: &Galaxy, q: &str) -> String {
    let q = js::trim(q);
    match seen(g, q) {
        Seen::Many(m) => {
            let names: Vec<&str> = m.iter().map(|&i| g.system(i).name.as_str()).collect();
            format!("\"{q}\" starts more than one system: {}", names.join(", "))
        }
        _ if !q.is_empty() && q.bytes().all(|b| b.is_ascii_digit()) => format!("no system has the id {q}"),
        _ => format!("no system called \"{q}\""),
    }
}

/// what is in the boxes and on the buttons of the planner
#[derive(Clone, Debug, PartialEq)]
pub struct Controls {
    pub from: String,
    pub to: String,
    pub via: String,
    pub how: How,
    pub hull: usize,
    pub jdc: u8,
    pub jfc: u8,
    /// the isotopes-a-light-year box as typed, and what it reads as
    pub iso_text: String,
    pub iso: f64,
    pub avoid_hs: bool,
}

impl Default for Controls {
    fn default() -> Controls {
        Controls::of(&Query::new("", ""))
    }
}

impl Controls {
    pub fn of(q: &Query) -> Controls {
        Controls {
            from: q.from.clone(),
            to: q.to.clone(),
            via: q.via.join(", "),
            how: q.how,
            hull: q.hull,
            jdc: q.jdc,
            jfc: q.jfc,
            iso_text: trim_number(q.iso_per_ly),
            iso: q.iso_per_ly,
            avoid_hs: q.avoid_hs,
        }
    }

    pub fn query(&self) -> Query {
        Query {
            from: self.from.clone(),
            to: self.to.clone(),
            via: parse_via(&self.via),
            how: self.how,
            hull: self.hull,
            jdc: self.jdc,
            jfc: self.jfc,
            iso_per_ly: self.iso,
            avoid_hs: self.avoid_hs,
        }
    }

    /// the isotopes box was typed in: digits and one point count, and what reads as a number is the figure
    pub fn typed_iso(&mut self) {
        let mut point = false;
        self.iso_text.retain(|c| {
            let ok = c.is_ascii_digit() || (c == '.' && !point);
            point |= c == '.';
            ok
        });
        self.iso = self.iso_text.parse::<f64>().unwrap_or(0.0);
    }

    /// a hull was picked: its own fuel figure goes in the box
    pub fn pick_hull(&mut self, hull: usize) {
        self.hull = hull;
        self.iso = HULLS[hull].iso_per_ly;
        self.iso_text = trim_number(self.iso);
    }
}

/// a figure as the box shows it: whole when it is whole
pub fn trim_number(x: f64) -> String {
    let s = to_fixed(x, 2);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// what a box says about its name: the words, whether they are bad news, and the systems to offer when the start of a name means several
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Say {
    pub text: String,
    pub bad: bool,
    pub pick: Vec<String>,
}

/// what the three boxes say about the names in them
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub from: Say,
    pub to: Say,
    pub via: Say,
}

pub fn said(g: &Galaxy, sde: &Sde, c: &Controls) -> Said {
    let one = |q: &str| match seen(g, q) {
        Seen::Blank => Say::default(),
        Seen::Is { system } => Say { text: describe(g, sde, system), bad: false, pick: Vec::new() },
        Seen::Many(m) => Say { text: trouble(g, q), bad: true, pick: m.iter().map(|&i| g.system(i).name.clone()).collect() },
        Seen::Nobody => Say { text: trouble(g, q), bad: true, pick: Vec::new() },
    };
    let via = parse_via(&c.via);
    let first_bad = via.iter().map(|v| one(v)).find(|s| s.bad);
    let via = first_bad.unwrap_or_else(|| Say {
        text: via.iter().filter_map(|v| g.resolve(v)).map(|i| format!("{} {}", g.system(i).name, sec_str(g.system(i).sec))).collect::<Vec<_>>().join(" · "),
        ..Say::default()
    });
    Said { from: one(&c.from), to: one(&c.to), via }
}

// ---- gate paths ------------------------------------------------------------------------------------------------------------------------

/// one stop on a gate path
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    /// the place of the system in the galaxy's list
    pub system: usize,
    /// a waypoint the person named
    pub via: bool,
}

/// what the other way would have been, for the tile that says so
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Other {
    pub how: How,
    pub jumps: usize,
    pub exposed: usize,
    /// the same stops in the same order
    pub same: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GatePath {
    pub how: How,
    pub stops: Vec<Stop>,
    pub other: Option<Other>,
}

impl GatePath {
    pub fn jumps(&self) -> usize {
        self.stops.len().saturating_sub(1)
    }

    /// the stops in low or null security (the end stops count)
    pub fn exposed(&self, g: &Galaxy) -> usize {
        self.stops.iter().filter(|s| exposed(g.system(s.system).sec)).count()
    }
}

/// why two systems may have no gate between them, when one of them is in a place that has none
fn gate_hint(a: &Sys, b: &Sys) -> &'static str {
    if [a, b].iter().any(|s| s.id >= 31_000_000 || s.region == 10_000_070) {
        " (wormhole and abyssal space have no stargates, and Pochven's lead only to each other)"
    } else {
        ""
    }
}

/// a stop in low or null security: where eve's band is not high, so the line is drawn once
pub fn exposed(sec: f64) -> bool {
    sec_band(sec) != Band::High
}

/// every segment of the chain `from, via…, to`, planned and joined: a stop where two segments meet is not shown twice. A name that means
/// nothing, or a segment with no gate path, is the words for why.
fn chain(g: &Galaxy, q: &Query, mode: Mode) -> Result<Vec<Stop>, String> {
    let names: Vec<&str> = std::iter::once(q.from.as_str())
        .chain(q.via.iter().map(String::as_str))
        .chain(std::iter::once(q.to.as_str()))
        .filter(|s| !js::trim(s).is_empty())
        .collect();
    let mut at = Vec::with_capacity(names.len());
    for n in &names {
        at.push(g.resolve(n).ok_or_else(|| trouble(g, n))?);
    }
    let mut stops: Vec<Stop> = Vec::new();
    for (k, pair) in at.windows(2).enumerate() {
        let route = g.find_gate_path(pair[0], pair[1], mode);
        if !route.found {
            let (a, b) = (g.system(pair[0]), g.system(pair[1]));
            return Err(format!("no gate path from {} to {}{}", a.name, b.name, gate_hint(a, b)));
        }
        let skip = usize::from(k > 0);
        stops.extend(route.legs.iter().skip(skip).map(|l| Stop { system: l.system, via: false }));
        // the waypoint is where this segment ends, unless it is the last
        if k + 2 < at.len()
            && let Some(last) = stops.last_mut()
        {
            last.via = true;
        }
    }
    Ok(stops)
}

fn gate_path(g: &Galaxy, q: &Query) -> Result<GatePath, String> {
    let Some(mode) = q.how.mode() else { return Err("not a gate path".into()) };
    let stops = chain(g, q, mode)?;
    let other_how = if q.how == How::Shortest { How::Safe } else { How::Shortest };
    let other = other_how.mode().and_then(|m| chain(g, q, m).ok()).map(|o| Other {
        how: other_how,
        jumps: o.len().saturating_sub(1),
        exposed: o.iter().filter(|s| exposed(g.system(s.system).sec)).count(),
        same: o.iter().map(|s| s.system).eq(stops.iter().map(|s| s.system)),
    });
    Ok(GatePath { how: q.how, stops, other })
}

// ---- what the page shows ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Good,
    Warn,
    Bad,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub label: &'static str,
    pub value: String,
    pub sub: String,
    pub tone: Tone,
}

/// a stop of a gate path, as a row
#[derive(Clone, Debug, PartialEq)]
pub struct GateRow {
    pub n: usize,
    pub name: String,
    pub region: String,
    pub sec: f64,
    pub via: bool,
}

/// a jump of a chain, as a row
#[derive(Clone, Debug, PartialEq)]
pub struct JumpRow {
    pub n: usize,
    pub from: String,
    pub to: String,
    /// where it lands
    pub region: String,
    pub sec: f64,
    pub ly: String,
    pub isotopes: String,
    pub fatigue: String,
    pub cooldown: String,
    /// the fatigue after the jump, in minutes: how loud it reads
    pub fatigue_min: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Rows {
    Gate(Vec<GateRow>),
    Jump(Vec<JumpRow>),
}

/// a plan, ready to draw
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub tiles: [Tile; 4],
    pub rows: Rows,
    /// what the itinerary panel says beside its title
    pub note: String,
    /// lines the planner warns with, one each
    pub warnings: Vec<String>,
    /// the names of the stops, one to a line, for the clipboard
    pub copy: String,
}

/// what the desk shows after a plan: a page, or the words for why there is none
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)] // one of these lives at a time, in the desk; boxing the page would only add a hop
pub enum Shown {
    Page(Page),
    Failed(String),
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// a time in minutes: whole minutes, hours and minutes from two hours
pub fn mins(x: f64) -> String {
    let m = x.round().max(0.0) as u64;
    if m >= 120 { format!("{}h {:02}m", m / 60, m % 60) } else { format!("{m}m") }
}

/// `+4 jumps`, `-2 jumps` or `same length`: the words for the tile that compares two ways
fn difference(other: usize, this: usize) -> String {
    match other.cmp(&this) {
        std::cmp::Ordering::Equal => "same length".to_string(),
        std::cmp::Ordering::Greater => format!("+{}", plural(other - this, "jump", "jumps")),
        std::cmp::Ordering::Less => format!("-{}", plural(this - other, "jump", "jumps")),
    }
}

fn gate_page(g: &Galaxy, sde: &Sde, p: &GatePath) -> Page {
    let exposed = p.exposed(g);
    let rows: Vec<GateRow> = p
        .stops
        .iter()
        .enumerate()
        .map(|(n, s)| {
            let sys = g.system(s.system);
            GateRow { n, name: sys.name.clone(), region: region_name(sde, sys), sec: sys.sec, via: s.via }
        })
        .collect();
    let (first, last) = (g.system(p.stops[0].system), g.system(p.stops[p.stops.len() - 1].system));
    // the least secure stop, the first of them
    let lowest = p.stops.iter().map(|s| g.system(s.system)).fold(first, |a, b| if b.sec < a.sec { b } else { a });
    let mut regions: Vec<u32> = Vec::new();
    for s in &p.stops {
        let r = g.system(s.system).region;
        if !regions.contains(&r) {
            regions.push(r);
        }
    }
    let where_ = |s: &Sys| region_name(sde, s);
    let any_null = p.stops.iter().any(|s| sec_band(g.system(s.system).sec) == Band::Null);
    let other = p.other.as_ref().map_or_else(
        || Tile { label: "THE OTHER WAY", value: "-".into(), sub: "there is no other way to plan it".into(), tone: Tone::Plain },
        |o| {
            let label = if o.how == How::Safe { "SAFER WAY" } else { "SHORTEST WAY" };
            if o.same {
                Tile {
                    label,
                    value: "the same".into(),
                    sub: if o.how == How::Safe { "already the safest way".into() } else { "already the shortest way".into() },
                    tone: Tone::Plain,
                }
            } else {
                Tile { label, value: difference(o.jumps, p.jumps()), sub: format!("{} low or null instead of {exposed}", o.exposed), tone: Tone::Plain }
            }
        },
    );
    let tiles = [
        Tile { label: "JUMPS", value: p.jumps().to_string(), sub: format!("{} to {}", first.name, last.name), tone: Tone::Plain },
        Tile {
            label: "LOW OR NULL",
            value: exposed.to_string(),
            sub: if exposed == 0 { "high security all the way".to_string() } else { format!("lowest {} at {}", sec_str(lowest.sec), lowest.name) },
            tone: if exposed == 0 {
                Tone::Good
            } else if any_null {
                Tone::Bad
            } else {
                Tone::Warn
            },
        },
        Tile {
            label: "REGIONS",
            value: regions.len().to_string(),
            sub: match (regions.first(), regions.last()) {
                (Some(a), Some(b)) if a != b => format!("{} to {}", sde.region(*a).map_or("?", |r| r.name), sde.region(*b).map_or("?", |r| r.name)),
                _ => where_(first),
            },
            tone: Tone::Plain,
        },
        other,
    ];
    let note = format!("{}{}", plural(p.jumps(), "jump", "jumps"), if exposed > 0 { format!(" · {exposed} low or null") } else { String::new() });
    let copy = rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join("\n");
    Page { tiles, rows: Rows::Gate(rows), note, warnings: Vec::new(), copy }
}

// ---- jump chains -----------------------------------------------------------------------------------------------------------------------

/// the range the skill gives a hull, in light-years
pub fn range_ly(hull: usize, jdc: u8) -> f64 {
    HULLS[hull].base_ly * (1.0 + 0.2 * f64::from(jdc))
}

/// the isotopes a hull burns for each light-year, after the Jump Fuel Conservation skill and the hull's own bonus
pub fn burn_per_ly(hull: usize, iso_per_ly: f64, jfc: u8) -> f64 {
    iso_per_ly * HULLS[hull].fuel_mult * (1.0 - 0.1 * f64::from(jfc))
}

fn jump_plan(g: &Galaxy, q: &Query) -> Plan {
    let h = &HULLS[q.hull];
    g.plan_jump(
        &q.from,
        &q.to,
        h.base_ly,
        Opts {
            jdc: Some(f64::from(q.jdc)),
            jfc: Some(f64::from(q.jfc)),
            iso_per_ly: Some(q.iso_per_ly),
            avoid_hs: q.avoid_hs,
            fuel_mult: Some(h.fuel_mult),
            wait_out_cooldown: true,
            regions: true,
        },
    )
}

/// the fatigue at the end of a chain, in minutes: two hours is a wait, four hours and ten minutes is a long one
pub fn fatigue_tone(minutes: f64) -> Tone {
    if minutes >= 250.0 {
        Tone::Bad
    } else if minutes >= 120.0 {
        Tone::Warn
    } else {
        Tone::Good
    }
}

fn jump_page(g: &Galaxy, sde: &Sde, q: &Query, p: &Plan) -> Page {
    let rows: Vec<JumpRow> = p
        .legs
        .iter()
        .enumerate()
        .map(|(i, l)| JumpRow {
            n: i + 1,
            from: g.system(l.from).name.clone(),
            to: g.system(l.to).name.clone(),
            region: region_name(sde, g.system(l.to)),
            sec: l.to_sec,
            ly: to_fixed(l.ly, 2),
            isotopes: num(Some(l.isotopes)),
            fatigue: mins(l.fatigue_after_min),
            cooldown: mins(l.cooldown_min),
            fatigue_min: l.fatigue_after_min,
        })
        .collect();
    let first = g.system(p.legs[0].from);
    let last = g.system(p.legs[p.legs.len() - 1].to);
    let fatigue = p.final_fatigue_min;
    let tiles = [
        Tile { label: "JUMPS", value: p.legs.len().to_string(), sub: format!("{} to {}", first.name, last.name), tone: Tone::Plain },
        Tile {
            label: "DISTANCE",
            value: format!("{} ly", to_fixed(p.total_ly, 1)),
            sub: format!("range {} ly a jump", to_fixed(p.range_ly, 1)),
            tone: Tone::Plain,
        },
        Tile {
            label: "FUEL",
            value: num(Some(p.total_isotopes)),
            sub: format!("isotopes, {} a light-year", num(Some(burn_per_ly(q.hull, q.iso_per_ly, q.jfc).round()))),
            tone: Tone::Plain,
        },
        Tile {
            label: "FATIGUE AT THE END",
            value: mins(fatigue),
            sub: format!("{} of cooldowns on the way", mins(p.total_cooldown_min)),
            tone: fatigue_tone(fatigue),
        },
    ];
    let mut copy: Vec<&str> = vec![first.name.as_str()];
    copy.extend(rows.iter().map(|r| r.to.as_str()));
    let copy = copy.join("\n");
    Page {
        tiles,
        note: format!("{} · {} ly · {} isotopes", plural(p.legs.len(), "jump", "jumps"), to_fixed(p.total_ly, 1), num(Some(p.total_isotopes))),
        rows: Rows::Jump(rows),
        warnings: p.warnings.clone(),
        copy,
    }
}

/// the whole plan of a query, or nothing when either end is blank (there is nothing to plan yet)
pub fn plan(g: &Galaxy, sde: &Sde, q: &Query) -> Option<Shown> {
    if js::trim(&q.from).is_empty() || js::trim(&q.to).is_empty() {
        return None;
    }
    if q.how != How::Jump {
        return Some(match gate_path(g, q) {
            Ok(p) => Shown::Page(gate_page(g, sde, &p)),
            Err(e) => Shown::Failed(e),
        });
    }
    for n in [&q.from, &q.to] {
        if g.resolve(n).is_none() {
            return Some(Shown::Failed(trouble(g, n)));
        }
    }
    if g.resolve(&q.from) == g.resolve(&q.to) {
        return Some(Shown::Failed("a jump chain needs two different systems".into()));
    }
    let p = jump_plan(g, q);
    Some(if p.found { Shown::Page(jump_page(g, sde, q, &p)) } else { Shown::Failed(format!("unreachable: {}", p.reason.as_deref().unwrap_or("no chain"))) })
}

/// where the buttons that show how it goes start: a handful of trips that show what the page does
pub struct Example {
    pub label: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub how: How,
    pub hull: usize,
    pub avoid_hs: bool,
}

pub const EXAMPLES: [Example; 4] = [
    Example { label: "Jita to Amarr", from: "Jita", to: "Amarr", how: How::Shortest, hull: START_HULL, avoid_hs: false },
    Example { label: "Hek to Jita, prefer safe", from: "Hek", to: "Jita", how: How::Safe, hull: START_HULL, avoid_hs: false },
    Example { label: "Amarr to Rens, shortest", from: "Amarr", to: "Rens", how: How::Shortest, hull: START_HULL, avoid_hs: false },
    Example { label: "a black ops chain", from: "Tama", to: "1DQ1-A", how: How::Jump, hull: START_HULL, avoid_hs: true },
];

impl Example {
    pub fn query(&self) -> Query {
        let mut q = Query::new(self.from, self.to);
        q.how = self.how;
        q.hull = self.hull;
        q.iso_per_ly = HULLS[self.hull].iso_per_ly;
        q.avoid_hs = self.avoid_hs;
        q
    }
}

pub const HINT: &str = "name where from and where to (a system's name, the start of it, or its id) and plan the way: the fewest jumps, \
the way that keeps out of low and null security, or a capital's chain of cyno jumps with its fuel and fatigue. The map is in the app: \
nothing is asked of the network.";

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (&'static Galaxy, &'static Sde) {
        (Galaxy::baked(), Sde::get())
    }

    fn page(q: &Query) -> Page {
        let (g, sde) = world();
        match plan(g, sde, q) {
            Some(Shown::Page(p)) => p,
            other => panic!("{q:?} made no page: {other:?}"),
        }
    }

    fn failed(q: &Query) -> String {
        let (g, sde) = world();
        match plan(g, sde, q) {
            Some(Shown::Failed(e)) => e,
            other => panic!("{q:?} did not fail: {other:?}"),
        }
    }

    fn gate_rows(p: &Page) -> &[GateRow] {
        match &p.rows {
            Rows::Gate(r) => r,
            Rows::Jump(_) => panic!("a chain, not a gate path"),
        }
    }

    #[test]
    fn at_most_three_stops_are_named_between_the_ends() {
        assert_eq!(parse_via("Rens, Hek"), ["Rens", "Hek"]);
        assert_eq!(parse_via("  a ,, b\n c , d , e "), ["a", "b", "c"]);
        assert!(parse_via(" , \n ").is_empty());
        assert!(parse_via("").is_empty());
    }

    #[test]
    fn the_command_line_names_where_from_and_where_to() {
        assert_eq!(split_command("jita amarr"), ("jita".to_string(), "amarr".to_string()));
        assert_eq!(split_command("Jita, New Caldari"), ("Jita".to_string(), "New Caldari".to_string()));
        assert_eq!(split_command("  jita  "), ("jita".to_string(), String::new()));
        assert_eq!(split_command(""), (String::new(), String::new()));
        assert_eq!(split_command("a\tb\u{a0}c"), ("a".to_string(), "b c".to_string()));
    }

    #[test]
    fn times_read_in_minutes_then_in_hours() {
        for (x, want) in [(0.0, "0m"), (0.4, "0m"), (0.5, "1m"), (119.4, "119m"), (119.5, "2h 00m"), (125.0, "2h 05m"), (300.0, "5h 00m"), (-5.0, "0m")] {
            assert_eq!(mins(x), want, "{x}");
        }
    }

    #[test]
    fn figures_in_the_boxes_are_whole_when_they_are_whole() {
        assert_eq!(trim_number(700.0), "700");
        assert_eq!(trim_number(2.5), "2.5");
        assert_eq!(trim_number(0.0), "0");
        assert_eq!(trim_number(10.0), "10");
        assert_eq!(trim_number(3.456), "3.46");
    }

    #[test]
    fn the_isotopes_box_keeps_digits_and_one_point() {
        let mut c = Controls { iso_text: "12a.5.3-".into(), ..Controls::default() };
        c.typed_iso();
        assert_eq!(c.iso_text, "12.53");
        assert!((c.iso - 12.53).abs() < 1e-12);
        c.iso_text.clear();
        c.typed_iso();
        assert_eq!(c.iso, 0.0);
        c.iso_text = ".".into();
        c.typed_iso();
        assert_eq!((c.iso_text.as_str(), c.iso), (".", 0.0));
    }

    #[test]
    fn picking_a_hull_puts_its_own_fuel_figure_in_the_box() {
        let mut c = Controls::default();
        assert_eq!((c.hull, c.iso), (START_HULL, HULLS[START_HULL].iso_per_ly));
        for (h, hull) in HULLS.iter().enumerate() {
            c.pick_hull(h);
            assert_eq!(c.hull, h);
            assert_eq!(c.iso, hull.iso_per_ly);
            assert_eq!(c.iso_text, trim_number(hull.iso_per_ly));
        }
    }

    #[test]
    fn the_boxes_and_the_query_say_the_same_thing() {
        let mut q = Query::new("Jita", "Amarr");
        q.via = vec!["Rens".into(), "Hek".into()];
        q.how = How::Safe;
        q.hull = 1;
        q.jdc = 3;
        q.jfc = 2;
        q.iso_per_ly = 123.5;
        q.avoid_hs = true;
        let c = Controls::of(&q);
        assert_eq!(c.via, "Rens, Hek");
        assert_eq!(c.query(), q);
        assert_eq!(Controls::default().query(), Query::new("", ""));
    }

    #[test]
    fn a_name_is_blank_one_system_several_or_nobody() {
        let (g, _) = world();
        assert_eq!(seen(g, "  "), Seen::Blank);
        assert!(matches!(seen(g, "jita"), Seen::Is { system } if g.system(system).name == "Jita"));
        assert!(matches!(seen(g, "30000142"), Seen::Is { system } if g.system(system).name == "Jita"));
        match seen(g, "J") {
            Seen::Many(m) => assert!(m.len() >= 2 && m.len() <= 6, "{}", m.len()),
            other => panic!("{other:?}"),
        }
        assert_eq!(seen(g, "Qqqqqq"), Seen::Nobody);
    }

    #[test]
    fn the_words_for_a_name_that_means_nothing_or_too_much() {
        let (g, _) = world();
        assert_eq!(trouble(g, "Nowhere"), "no system called \"Nowhere\"");
        assert_eq!(trouble(g, "12"), "no system has the id 12");
        assert!(trouble(g, "J").starts_with("\"J\" starts more than one system: "), "{}", trouble(g, "J"));
    }

    #[test]
    fn each_box_says_what_its_name_is() {
        let (g, sde) = world();
        let mut c = Controls { from: "jita".into(), to: "J".into(), via: "Rens, Hek".into(), ..Controls::default() };
        let s = said(g, sde, &c);
        assert_eq!(s.from, Say { text: "Jita · 0.9 · The Forge".into(), bad: false, pick: vec![] });
        assert!(s.to.bad && !s.to.pick.is_empty(), "{:?}", s.to);
        assert_eq!(s.via.text, "Rens 0.9 · Hek 0.8");
        assert!(!s.via.bad);
        c.via = "Rens, Nowhere".into();
        let s = said(g, sde, &c);
        assert!(s.via.bad && s.via.text == "no system called \"Nowhere\"", "{:?}", s.via);
        assert_eq!(said(g, sde, &Controls::default()), Said::default());
    }

    #[test]
    fn nothing_is_planned_until_both_ends_are_named() {
        let (g, sde) = world();
        assert!(plan(g, sde, &Query::new("", "")).is_none());
        assert!(plan(g, sde, &Query::new("Jita", "  ")).is_none());
        assert!(plan(g, sde, &Query::new("", "Amarr")).is_none());
    }

    #[test]
    fn jita_to_amarr_is_eleven_jumps_with_one_low_security_stop() {
        let p = page(&Query::new("Jita", "Amarr"));
        let rows = gate_rows(&p);
        assert_eq!(rows.len(), 12);
        assert_eq!((rows[0].name.as_str(), rows[11].name.as_str()), ("Jita", "Amarr"));
        assert!(rows.iter().all(|r| !r.via));
        assert!(rows.iter().enumerate().all(|(i, r)| r.n == i));
        assert_eq!(p.note, "11 jumps · 1 low or null");
        assert_eq!(p.tiles.iter().map(|t| t.label).collect::<Vec<_>>(), ["JUMPS", "LOW OR NULL", "REGIONS", "SAFER WAY"]);
        assert_eq!((p.tiles[0].value.as_str(), p.tiles[0].sub.as_str()), ("11", "Jita to Amarr"));
        assert_eq!((p.tiles[1].value.as_str(), p.tiles[1].sub.as_str(), p.tiles[1].tone), ("1", "lowest 0.4 at Ahbazon", Tone::Warn));
        assert_eq!((p.tiles[2].value.as_str(), p.tiles[2].sub.as_str()), ("4", "The Forge to Domain"));
        assert_eq!((p.tiles[3].value.as_str(), p.tiles[3].sub.as_str()), ("the same", "already the safest way"));
        assert_eq!(p.copy.lines().count(), 12);
        assert!(p.copy.starts_with("Jita\nIkuchi\n") && p.copy.ends_with("\nAmarr"));
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn the_safe_way_round_is_longer_and_keeps_out_of_low_security() {
        let mut q = Query::new("Hek", "Jita");
        q.how = How::Safe;
        let p = page(&q);
        assert_eq!(p.tiles[0].value, "19");
        assert_eq!((p.tiles[1].value.as_str(), p.tiles[1].sub.as_str(), p.tiles[1].tone), ("0", "high security all the way", Tone::Good));
        assert_eq!((p.tiles[3].label, p.tiles[3].value.as_str(), p.tiles[3].sub.as_str()), ("SHORTEST WAY", "-10 jumps", "4 low or null instead of 0"));
        assert_eq!(p.note, "19 jumps");
        q.how = How::Shortest;
        let p = page(&q);
        assert_eq!(p.tiles[0].value, "9");
        assert_eq!((p.tiles[3].label, p.tiles[3].value.as_str(), p.tiles[3].sub.as_str()), ("SAFER WAY", "+10 jumps", "0 low or null instead of 4"));
        assert_eq!(p.note, "9 jumps · 4 low or null");
    }

    #[test]
    fn a_way_can_name_stops_and_they_show_once_and_marked() {
        let mut q = Query::new("Jita", "Amarr");
        q.via = vec!["Dodixie".into(), "Rens".into()];
        let p = page(&q);
        let rows = gate_rows(&p);
        let marked: Vec<&str> = rows.iter().filter(|r| r.via).map(|r| r.name.as_str()).collect();
        assert_eq!(marked, ["Dodixie", "Rens"]);
        assert_eq!((rows[0].name.as_str(), rows[rows.len() - 1].name.as_str()), ("Jita", "Amarr"));
        assert!(rows.windows(2).all(|w| w[0].name != w[1].name), "a stop where two parts meet shows twice");
        assert!(rows.iter().enumerate().all(|(i, r)| r.n == i));
        // each part is the fewest jumps on its own, so the whole is no shorter than going straight
        let straight = page(&Query::new("Jita", "Amarr"));
        assert!(rows.len() > gate_rows(&straight).len());
    }

    #[test]
    fn a_way_from_a_system_to_itself_is_one_stop() {
        let p = page(&Query::new("Jita", "jita"));
        assert_eq!((gate_rows(&p).len(), p.tiles[0].value.as_str(), p.note.as_str()), (1, "0", "0 jumps"));
    }

    #[test]
    fn a_plan_that_cannot_be_made_says_why() {
        assert_eq!(failed(&Query::new("Jita", "Nowhere")), "no system called \"Nowhere\"");
        assert!(failed(&Query::new("J", "Amarr")).starts_with("\"J\" starts more than one system: "));
        let mut q = Query::new("Jita", "Amarr");
        q.via = vec!["Nowhere".into()];
        assert_eq!(failed(&q), "no system called \"Nowhere\"");
        // wormhole space has no gates; Pochven's gates lead only to each other
        assert_eq!(
            failed(&Query::new("Jita", "J105443")),
            "no gate path from Jita to J105443 (wormhole and abyssal space have no stargates, and Pochven's lead only to each other)"
        );
        let (g, _) = world();
        let pochven = g.systems().iter().find(|s| s.region == 10_000_070).expect("a Pochven system").name.clone();
        assert!(failed(&Query::new("Jita", &pochven)).starts_with(&format!("no gate path from Jita to {pochven} (")));
        let mut q = Query::new("Jita", "Jita");
        q.how = How::Jump;
        assert_eq!(failed(&q), "a jump chain needs two different systems");
        q.to = "Nowhere".into();
        assert_eq!(failed(&q), "no system called \"Nowhere\"");
    }

    #[test]
    fn a_chain_within_the_range_is_one_jump() {
        let mut q = Query::new("Dodixie", "Hek");
        q.how = How::Jump;
        let p = page(&q);
        let Rows::Jump(rows) = &p.rows else { panic!("a chain") };
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].from.as_str(), rows[0].to.as_str()), ("Dodixie", "Hek"));
        assert_eq!(p.tiles[0].value, "1");
    }

    #[test]
    fn a_black_ops_chain_to_a_null_security_system_is_seven_jumps_with_fatigue() {
        let q = EXAMPLES[3].query();
        let p = page(&q);
        let Rows::Jump(rows) = &p.rows else { panic!("a chain") };
        assert_eq!(rows.len(), 7);
        assert_eq!((rows[0].from.as_str(), rows[6].to.as_str()), ("Tama", "1DQ1-A"));
        assert!(rows.iter().enumerate().all(|(i, r)| r.n == i + 1));
        assert!(rows.windows(2).all(|w| w[0].to == w[1].from), "each jump starts where the last landed");
        assert_eq!(p.tiles.iter().map(|t| t.label).collect::<Vec<_>>(), ["JUMPS", "DISTANCE", "FUEL", "FATIGUE AT THE END"]);
        assert_eq!(p.tiles[0].value, "7");
        assert_eq!(p.tiles[1].value, "50.3 ly");
        assert_eq!(p.tiles[1].sub, "range 8.0 ly a jump");
        assert_eq!(p.tiles[2].value, "17,615");
        assert_eq!(p.tiles[2].sub, "isotopes, 350 a light-year");
        assert_eq!(p.tiles[3].value, "5h 00m");
        assert_eq!(p.tiles[3].tone, Tone::Bad);
        assert_eq!(p.copy.lines().count(), 8);
        assert!(p.copy.starts_with("Tama\n") && p.copy.ends_with("\n1DQ1-A"));
        assert!(p.note.starts_with("7 jumps · 50.3 ly · 17,615 isotopes"), "{}", p.note);
    }

    #[test]
    fn the_skills_set_the_range_and_the_burn() {
        assert_eq!(range_ly(3, 5), 8.0);
        assert_eq!(range_ly(3, 0), 4.0);
        assert_eq!(range_ly(0, 5), 6.0);
        assert!((burn_per_ly(3, 700.0, 5) - 350.0).abs() < 1e-9);
        assert!((burn_per_ly(3, 700.0, 0) - 700.0).abs() < 1e-9);
        assert!((burn_per_ly(4, 9100.0, 0) - 4550.0).abs() < 1e-9);
    }

    #[test]
    fn a_chain_that_cannot_be_made_says_why() {
        let probe = |from: &str, to: &str, hull: usize, jdc: u8| {
            let mut q = Query::new(from, to);
            q.how = How::Jump;
            q.hull = hull;
            q.jdc = jdc;
            q.avoid_hs = true;
            failed(&q)
        };
        // the planner stops where no system lies within the range, and says where and how far it could reach
        assert_eq!(probe("Tama", "1DQ1-A", 0, 0), "unreachable: no midpoint within 3.0 LY of Agaullores");
        assert_eq!(probe("Amarr", "Jita", 4, 0), "unreachable: no midpoint within 5.0 LY of Carrou");
        // a wormhole system sits on the map, but no chain gets there
        assert_eq!(probe("Jita", "J105443", 3, 5), "unreachable: no midpoint within 8.0 LY of FMH-OV");
    }

    #[test]
    fn a_stop_is_exposed_when_eves_band_for_it_is_not_high() {
        for (sec, want) in [(1.0, false), (0.5, false), (0.45, false), (0.449_999, true), (0.1, true), (0.0, true), (-0.3, true), (-1.0, true)] {
            assert_eq!(exposed(sec), want, "{sec}");
        }
    }

    #[test]
    fn the_wait_at_the_end_of_a_chain_is_plain_from_two_hours_and_bad_from_four_hours_ten() {
        for (min, want) in [(0.0, Tone::Good), (119.9, Tone::Good), (120.0, Tone::Warn), (249.9, Tone::Warn), (250.0, Tone::Bad), (300.0, Tone::Bad)] {
            assert_eq!(fatigue_tone(min), want, "{min}");
        }
    }

    #[test]
    fn only_a_place_without_gates_is_given_the_reason() {
        let at = |id: u32, region: u32| Sys { id, name: String::new(), region, sec: 0.5, x: 0.0, y: 0.0, z: 0.0 };
        let hint = " (wormhole and abyssal space have no stargates, and Pochven's lead only to each other)";
        let k = at(30_000_142, 10_000_002);
        assert_eq!(gate_hint(&k, &k), "");
        assert_eq!(gate_hint(&k, &at(30_999_999, 10_000_002)), "");
        assert_eq!(gate_hint(&k, &at(31_000_000, 10_000_002)), hint);
        assert_eq!(gate_hint(&at(31_000_001, 11_000_001), &k), hint);
        assert_eq!(gate_hint(&k, &at(30_000_001, 10_000_070)), hint);
        assert_eq!(gate_hint(&at(30_000_001, 10_000_070), &k), hint);
        assert_eq!(gate_hint(&k, &at(30_000_001, 10_000_069)), "");
        assert_eq!(gate_hint(&k, &at(30_000_001, 10_000_071)), "");
    }

    #[test]
    fn a_start_of_exactly_two_names_offers_both() {
        let (g, _) = world();
        let prefix = g
            .systems()
            .iter()
            .flat_map(|s| (2..=s.name.len()).map(|n| s.name[..n].to_string()).collect::<Vec<_>>())
            .find(|p| g.resolve(p).is_none() && g.starting(p, 6).len() == 2)
            .expect("a start of exactly two names");
        match seen(g, &prefix) {
            Seen::Many(m) => assert_eq!(m.len(), 2, "{prefix}"),
            other => panic!("{prefix}: {other:?}"),
        }
    }

    #[test]
    fn the_lowest_stop_is_the_first_of_the_least_secure() {
        let names = [
            "Jita",
            "Amarr",
            "Hek",
            "Rens",
            "Dodixie",
            "Tama",
            "Ahbazon",
            "Perimeter",
            "Uedama",
            "Sivala",
            "Otanuomi",
            "Nourvukaiken",
            "Aphend",
            "Huola",
            "Pator",
            "Hed-GP",
            "Jan",
        ];
        let mut seen_low = 0;
        for a in names {
            for b in names {
                for how in [How::Shortest, How::Safe] {
                    let mut q = Query::new(a, b);
                    q.how = how;
                    let Some(Shown::Page(p)) = plan(Galaxy::baked(), Sde::get(), &q) else { continue };
                    let rows = gate_rows(&p);
                    let least = rows.iter().map(|r| r.sec).fold(f64::INFINITY, f64::min);
                    if !exposed(least) {
                        continue;
                    }
                    seen_low += 1;
                    let first = rows.iter().find(|r| r.sec == least).expect("a stop");
                    assert_eq!(p.tiles[1].sub, format!("lowest {} at {}", sec_str(least), first.name), "{a} to {b} ({how:?})");
                }
            }
        }
        assert!(seen_low > 20, "{seen_low} routes pass through low or null");
        // two neighbours as low as each other: the first of them, whichever way the route runs
        let (g, _) = world();
        let (a, b) = g
            .systems()
            .iter()
            .filter(|s| exposed(s.sec))
            .find_map(|s| {
                g.neighbours(s.id).iter().filter_map(|&n| g.index_of(n)).map(|i| g.system(i)).find(|t| t.sec == s.sec && t.id != s.id).map(|t| (s, t))
            })
            .expect("two gated neighbours of one low security");
        for (from, to) in [(a, b), (b, a)] {
            let p = page(&Query::new(&from.id.to_string(), &to.id.to_string()));
            assert_eq!(p.tiles[1].sub, format!("lowest {} at {}", sec_str(from.sec), from.name), "{} to {}", from.name, to.name);
        }
    }

    #[test]
    fn every_example_makes_a_page() {
        for e in &EXAMPLES {
            let _ = page(&e.query());
        }
    }

    #[test]
    fn what_the_boxes_say_is_what_the_plan_reads() {
        // 700 a light-year at the start, as the black ops hull burns it
        let c = Controls::default();
        assert_eq!(c.iso, 700.0);
        assert_eq!(c.iso_text, "700");
        assert!(c.jdc == 5 && c.jfc == 5 && c.how == How::Shortest && !c.avoid_hs);
        for h in &HULLS {
            assert!(h.iso_per_ly > 0.0 && h.base_ly > 0.0 && h.fuel_mult > 0.0);
        }
    }
}
