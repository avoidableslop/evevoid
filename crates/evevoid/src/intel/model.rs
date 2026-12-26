//! What the intel desk reads and decides, with no window and no clock: how a pasted local list becomes a roster over ESI's public routes,
//! how the three tables order themselves, and what the tiles and the notes say.
//!
//! The roster follows eve's resolve service (`server/services/intel-resolve.ts`): the names go to `/universe/ids/` (the pilots among
//! them), every pilot's corporation and alliance come from ONE `/characters/affiliation/` call, security status only exists on the pilot's
//! own sheet so only the first [`SEC_CAP`] pilots are asked for it (a few at a time), and the corporations and alliances are named in one
//! `/universe/names/` call. A failed names call or a failed affiliation call fails the roster, loudly: an outage must not read as "nobody".
//!
//! Where this differs from eve, on purpose: a name ESI does not know is counted and said; a sheet that did not come is counted and said
//! (eve leaves a dash); distances sort by how far they are (km and AU brought to metres), where eve sorts by the number in front of the unit,
//! so 12 AU and 12 km tie there; words sort case-insensitively, where eve asks the browser's collator.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering as Atomic};

use evo_core::format::to_fixed;
use evo_esi::{Affiliation, Error, Esi, MAX_IDS, MAX_NAMES};
use evo_intel::{DscanRow, top_counts};

/// the most pilots whose security status is looked up: one request each, so a roster of five hundred is not five hundred requests
pub const SEC_CAP: usize = 60;
/// the most names asked about in one paste: what `/universe/ids/` takes in one call
pub const NAME_CAP: usize = MAX_NAMES;
/// sheets asked for at once; the feed's own limit for a window
pub const AT_ONCE: usize = 6;
// a roster of NAME_CAP pilots names at most twice that many corporations and alliances, which is what `/universe/names/` takes
const _: () = assert!(2 * NAME_CAP <= MAX_IDS);

/// the tiles name this many of the biggest corporations and alliances (only the first of each is shown, as on the web)
pub const TOP: usize = 6;

/// where a roster has got to; later steps compare greater, and within the sheets the count does
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Names,
    Affiliation,
    Sheets { done: usize, of: usize },
    Orgs,
}

/// the line that says what a roster is waiting for
pub fn step_text(s: Step) -> String {
    match s {
        Step::Names => "asking ESI who these are".into(),
        Step::Affiliation => "asking who they fly with".into(),
        Step::Sheets { done, of } => format!("reading security status, {done} of {of}"),
        Step::Orgs => "naming their corporations and alliances".into(),
    }
}

/// the step a shared state moves to: never backwards, since the sheets come in on several threads and report in any order
pub fn advance(now: Option<Step>, next: Step) -> Step {
    match now {
        Some(n) if n >= next => n,
        _ => next,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pilot {
    pub id: u64,
    pub name: String,
    pub corp_id: Option<u64>,
    pub alliance_id: Option<u64>,
    pub corp: Option<String>,
    pub alliance: Option<String>,
    pub sec: Option<f64>,
}

/// what a roster came to, and what did not
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roster {
    pub pilots: Vec<Pilot>,
    /// names sent to ESI
    pub asked: usize,
    /// names beyond [`NAME_CAP`], not sent
    pub cut: usize,
    /// the security status was looked up for this many only (set when there were more pilots than that)
    pub sec_cap: Option<usize>,
    /// sheets that were asked for and did not come
    pub sec_failed: usize,
    /// the corporations' and alliances' names did not come, so their numbers stand in
    pub orgs_unnamed: bool,
}

/// the pilots among `names`, with who they fly with and their standing. `step` is told where it has got to (from any thread).
pub fn resolve(esi: &Esi, names: &[String], step: &(dyn Fn(Step) + Sync)) -> Result<Roster, Error> {
    let sent = &names[..names.len().min(NAME_CAP)];
    let mut roster = Roster { asked: sent.len(), cut: names.len() - sent.len(), ..Roster::default() };
    if sent.is_empty() {
        return Ok(roster);
    }
    step(Step::Names);
    let found = esi.universe_ids(sent)?;
    // the same pilot twice (two spellings of one name) is one pilot
    let mut ids: Vec<u64> = Vec::new();
    let mut named: Vec<(u64, &str)> = Vec::new();
    for c in found.kind("characters") {
        if !ids.contains(&c.id) {
            ids.push(c.id);
            named.push((c.id, c.name.as_str()));
        }
    }
    if ids.is_empty() {
        return Ok(roster);
    }

    step(Step::Affiliation);
    let affiliation: HashMap<u64, Affiliation> = esi.affiliations(&ids)?.into_iter().map(|a| (a.character_id, a)).collect();

    let asked_sheets = &ids[..ids.len().min(SEC_CAP)];
    let (sec, failed) = sheets(esi, asked_sheets, step);
    roster.sec_failed = failed;
    roster.sec_cap = (ids.len() > SEC_CAP).then_some(SEC_CAP);

    step(Step::Orgs);
    let mut orgs: Vec<u64> = Vec::new();
    for id in &ids {
        if let Some(a) = affiliation.get(id) {
            for o in std::iter::once(a.corporation_id).chain(a.alliance_id) {
                if !orgs.contains(&o) {
                    orgs.push(o);
                }
            }
        }
    }
    let org_name: HashMap<u64, String> = if orgs.is_empty() {
        HashMap::new()
    } else {
        match esi.names(&orgs) {
            Ok(v) => v.into_iter().map(|n| (n.id, n.name)).collect(),
            Err(_) => {
                roster.orgs_unnamed = true;
                HashMap::new()
            }
        }
    };
    let called = |id: u64| org_name.get(&id).cloned().unwrap_or_else(|| format!("#{id}"));
    roster.pilots = named
        .into_iter()
        .map(|(id, name)| {
            let a = affiliation.get(&id);
            let (corp_id, alliance_id) = (a.map(|a| a.corporation_id), a.and_then(|a| a.alliance_id));
            Pilot { id, name: name.to_string(), corp_id, alliance_id, corp: corp_id.map(called), alliance: alliance_id.map(called), sec: sec.get(&id).copied() }
        })
        .collect();
    Ok(roster)
}

/// the security status of each of `ids`, asked for [`AT_ONCE`] at a time, and how many sheets did not come (a pilot ESI gives no status
/// to is not a failure)
fn sheets(esi: &Esi, ids: &[u64], step: &(dyn Fn(Step) + Sync)) -> (HashMap<u64, f64>, usize) {
    let of = ids.len();
    step(Step::Sheets { done: 0, of });
    let (next, done, failed) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let got = Mutex::new(HashMap::new());
    let work = || {
        while let Some(&id) = ids.get(next.fetch_add(1, Atomic::SeqCst)) {
            match esi.character(id) {
                Ok(sheet) => {
                    if let Some(v) = sheet.security_status {
                        got.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id, v);
                    }
                }
                Err(_) => {
                    failed.fetch_add(1, Atomic::SeqCst);
                }
            }
            step(Step::Sheets { done: done.fetch_add(1, Atomic::SeqCst) + 1, of });
        }
    };
    std::thread::scope(|s| {
        // this thread works too, so a machine that cannot start another still gets every sheet asked for
        for _ in 1..AT_ONCE.min(of) {
            let _ = std::thread::Builder::new().name("esi-sheet".into()).spawn_scoped(s, work);
        }
        work();
    });
    (got.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner), failed.into_inner())
}

/// the lines under the pilots' header that say what the roster is not: what was cut, what was not found, what did not come
pub fn notes(r: &Roster) -> Vec<String> {
    let mut out = Vec::new();
    if r.cut > 0 {
        let (n, verb) = if r.cut == 1 { ("name", "was") } else { ("names", "were") };
        out.push(format!("{} {n} past the first {NAME_CAP} {verb} not asked about", r.cut));
    }
    let missed = r.asked.saturating_sub(r.pilots.len());
    if missed > 0 {
        out.push(format!(
            "{missed} of {} names {} not {} ESI knows",
            r.asked,
            if missed == 1 { "is" } else { "are" },
            if missed == 1 { "a pilot" } else { "pilots" }
        ));
    }
    if let Some(n) = r.sec_cap {
        out.push(format!("security status for the first {n} only"));
    }
    if r.sec_failed > 0 {
        out.push(format!("{} security status{} did not come from ESI", r.sec_failed, if r.sec_failed == 1 { "" } else { "es" }));
    }
    if r.orgs_unnamed {
        out.push("corporation and alliance names did not come: their numbers are shown".to_string());
    }
    out
}

/// a security status the way the web prints it: one decimal, a dash when there is none
pub fn sec_text(sec: Option<f64>) -> String {
    sec.filter(|s| s.is_finite()).map_or("-".to_string(), |s| to_fixed(s, 1))
}

/// names with how many pilots each has
pub type Counts = Vec<(String, usize)>;

/// the biggest alliances and corporations of a roster by pilots, most first, ties in the order they came (the tiles show the first of each)
pub fn tops(pilots: &[Pilot]) -> (Counts, Counts) {
    (top_counts(pilots.iter().map(|p| p.alliance.as_deref()), TOP), top_counts(pilots.iter().map(|p| p.corp.as_deref()), TOP))
}

// ---- ordering ----------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
}

impl Dir {
    pub fn flip(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
        }
    }
}

/// which column a table is ordered by and which way, if it is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order<K>(pub Option<(K, Dir)>);

impl<K: Copy + PartialEq> Order<K> {
    /// a click on a header: the same column turns the order over, another starts the order that suits it (A to Z for words, most first for
    /// numbers), as the web's tables do
    pub fn click(&mut self, key: K, words: bool) {
        self.0 = Some(match self.0 {
            Some((k, d)) if k == key => (k, d.flip()),
            _ => (key, if words { Dir::Up } else { Dir::Down }),
        });
    }

    pub fn dir_of(&self, key: K) -> Option<Dir> {
        self.0.filter(|(k, _)| *k == key).map(|(_, d)| d)
    }
}

fn gone(v: Option<f64>) -> bool {
    v.is_none_or(|x| !x.is_finite())
}

/// numbers by value; a missing one (none, or not finite) sinks last whichever way the order runs, as on the web
pub fn cmp_num(a: Option<f64>, b: Option<f64>, dir: Dir) -> Ordering {
    match (gone(a), gone(b)) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let o = a.unwrap_or(0.0).total_cmp(&b.unwrap_or(0.0));
            if dir == Dir::Down { o.reverse() } else { o }
        }
    }
}

/// words by their letters without regard to case, a lower case letter before its capital when only that differs; a missing one sinks last
pub fn cmp_text(a: Option<&str>, b: Option<&str>, dir: Dir) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => {
            let o = a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| b.cmp(a));
            if dir == Dir::Down { o.reverse() } else { o }
        }
    }
}

/// the rows in the order a table shows them (indices; the sort is stable, so equal rows stay as they came)
pub fn arrange<T>(rows: &[T], cmp: impl Fn(&T, &T) -> Ordering) -> Vec<usize> {
    let mut at: Vec<usize> = (0..rows.len()).collect();
    at.sort_by(|a, b| cmp(&rows[*a], &rows[*b]));
    at
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PilotCol {
    Pilot,
    Corp,
    Alliance,
    Sec,
}

impl PilotCol {
    pub fn words(self) -> bool {
        self != PilotCol::Sec
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactCol {
    Name,
    Type,
    Dist,
}

impl ContactCol {
    pub fn words(self) -> bool {
        self != ContactCol::Dist
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigCol {
    Code,
    Site,
    Type,
    Str,
}

impl SigCol {
    pub fn words(self) -> bool {
        self != SigCol::Str
    }
}

pub fn pilot_order(pilots: &[Pilot], o: Order<PilotCol>) -> Vec<usize> {
    let Some((col, dir)) = o.0 else { return (0..pilots.len()).collect() };
    arrange(pilots, |a, b| match col {
        PilotCol::Pilot => cmp_text(Some(&a.name), Some(&b.name), dir),
        PilotCol::Corp => cmp_text(a.corp.as_deref(), b.corp.as_deref(), dir),
        PilotCol::Alliance => cmp_text(a.alliance.as_deref(), b.alliance.as_deref(), dir),
        PilotCol::Sec => cmp_num(a.sec, b.sec, dir),
    })
}

pub fn contact_order(rows: &[DscanRow], o: Order<ContactCol>) -> Vec<usize> {
    let Some((col, dir)) = o.0 else { return (0..rows.len()).collect() };
    arrange(rows, |a, b| match col {
        ContactCol::Name => cmp_text(Some(&a.name), Some(&b.name), dir),
        ContactCol::Type => cmp_text(Some(&a.type_name), Some(&b.type_name), dir),
        ContactCol::Dist => cmp_num(metres(&a.distance), metres(&b.distance), dir),
    })
}

pub fn sig_order(rows: &[evo_intel::SigRow], o: Order<SigCol>) -> Vec<usize> {
    let Some((col, dir)) = o.0 else { return (0..rows.len()).collect() };
    arrange(rows, |a, b| match col {
        SigCol::Code => cmp_text(Some(&a.code), Some(&b.code), dir),
        SigCol::Site => cmp_text(Some(&a.name), Some(&b.name), dir),
        SigCol::Type => cmp_text(Some(&a.kind), Some(&b.kind), dir),
        SigCol::Str => cmp_num(lead_number(&a.strength), lead_number(&b.strength), dir),
    })
}

const AU_IN_METRES: f64 = 149_597_870_700.0;

/// a scanned distance (`12.3 AU`, `1,234 km`, `560 m`) in metres; none when it is not one
pub fn metres(s: &str) -> Option<f64> {
    let low = s.trim().to_ascii_lowercase();
    let (body, unit) = if let Some(b) = low.strip_suffix("km") {
        (b, 1000.0)
    } else if let Some(b) = low.strip_suffix("au") {
        (b, AU_IN_METRES)
    } else {
        (low.strip_suffix('m')?, 1.0)
    };
    let digits: String = body.trim().chars().filter(|c| *c != ',').collect();
    digits.parse::<f64>().ok().map(|v| v * unit)
}

/// the number a text starts with, as `parseFloat` reads it (`87.5%` is 87.5); none when it does not start with one
pub fn lead_number(s: &str) -> Option<f64> {
    let t = s.trim_start();
    let b = t.as_bytes();
    let mut end = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    end += digits(end);
    if b.get(end) == Some(&b'.') {
        let frac = digits(end + 1);
        if frac > 0 {
            end += 1 + frac;
        }
    }
    // a sign alone or no digits at all is not a number, and does not parse as one
    t[..end].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use evo_esi::{Reply, Transport};
    use std::sync::Arc;

    const T0: u64 = 1_798_299_000;

    type PostRoute = Box<dyn Fn(&str, &str) -> Result<Reply, String> + Send + Sync>;
    type GetRoute = Box<dyn Fn(&str) -> Result<Reply, String> + Send + Sync>;

    /// a stand-in for the four routes: `body` answers each by its path
    struct Routes {
        post: PostRoute,
        get: GetRoute,
        log: Arc<Mutex<Vec<String>>>,
    }

    impl Transport for Routes {
        fn get(&self, url: &str, _etag: Option<&str>) -> Result<Reply, String> {
            self.log.lock().unwrap().push(format!("GET {}", url.split("/latest").nth(1).unwrap_or(url)));
            (self.get)(url)
        }

        fn post(&self, url: &str, body: &str) -> Result<Reply, String> {
            self.log.lock().unwrap().push(format!("POST {} {body}", url.split("/latest").nth(1).unwrap_or(url)));
            (self.post)(url, body)
        }
    }

    fn ok(body: &str) -> Result<Reply, String> {
        Ok(Reply { status: 200, expires: Some(T0 + 3600), body: body.into(), ..Reply::default() })
    }

    fn esi(
        post: impl Fn(&str, &str) -> Result<Reply, String> + Send + Sync + 'static,
        get: impl Fn(&str) -> Result<Reply, String> + Send + Sync + 'static,
    ) -> (Esi, Arc<Mutex<Vec<String>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let t = Routes { post: Box::new(post), get: Box::new(get), log: log.clone() };
        (Esi::new("http://stand-in/latest", Box::new(t), Box::new(|| T0)), log)
    }

    fn names(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("Pilot {i:03}")).collect()
    }

    /// every name is a pilot with id 1000 + its number; corporation 5000 + id % 3 (alliance 7000 for two of them); every sheet has a status
    fn world() -> (Esi, Arc<Mutex<Vec<String>>>) {
        esi(
            |url, body| {
                let v: serde_json::Value = serde_json::from_str(body).unwrap();
                if url.ends_with("/universe/ids/") {
                    let rows: Vec<String> = v
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|n| {
                            let n = n.as_str().unwrap();
                            format!(r#"{{"id":{},"name":"{n}"}}"#, 1000 + n[6..].parse::<u64>().unwrap())
                        })
                        .collect();
                    ok(&format!(r#"{{"characters":[{}]}}"#, rows.join(",")))
                } else if url.ends_with("/characters/affiliation/") {
                    let rows: Vec<String> = v
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|id| {
                            let id = id.as_u64().unwrap();
                            let corp = 5000 + id % 3;
                            let ally = if id % 3 == 2 { String::new() } else { r#","alliance_id":7000"#.to_string() };
                            format!(r#"{{"character_id":{id},"corporation_id":{corp}{ally}}}"#)
                        })
                        .collect();
                    ok(&format!("[{}]", rows.join(",")))
                } else {
                    let rows: Vec<String> = v
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|id| {
                            let id = id.as_u64().unwrap();
                            let (cat, name) = if id == 7000 { ("alliance", "Lantern Accord".to_string()) } else { ("corporation", format!("Corp {id}")) };
                            format!(r#"{{"category":"{cat}","id":{id},"name":"{name}"}}"#)
                        })
                        .collect();
                    ok(&format!("[{}]", rows.join(",")))
                }
            },
            |url| {
                let id: u64 = url.split("/characters/").nth(1).unwrap().trim_end_matches('/').parse().unwrap();
                ok(&format!(r#"{{"name":"x","corporation_id":5000,"security_status":{}}}"#, (id % 20) as f64 / 2.0 - 5.0))
            },
        )
    }

    fn silent(_: Step) {}

    #[test]
    fn a_roster_is_built_from_four_kinds_of_request_and_the_pilots_come_in_the_order_esi_gave_them() {
        let (esi, log) = world();
        let r = resolve(&esi, &names(5), &silent).unwrap();
        assert_eq!((r.asked, r.cut, r.sec_cap, r.sec_failed, r.orgs_unnamed), (5, 0, None, 0, false));
        let ids: Vec<u64> = r.pilots.iter().map(|p| p.id).collect();
        assert_eq!(ids, [1000, 1001, 1002, 1003, 1004]);
        let p = &r.pilots[0];
        assert_eq!((p.name.as_str(), p.corp_id, p.alliance_id), ("Pilot 000", Some(5001), Some(7000)));
        assert_eq!((p.corp.as_deref(), p.alliance.as_deref()), (Some("Corp 5001"), Some("Lantern Accord")));
        assert_eq!(p.sec, Some(1000.0 % 20.0 / 2.0 - 5.0));
        let q = &r.pilots[1];
        assert_eq!((q.corp_id, q.alliance_id, q.alliance.as_deref()), (Some(5002), None, None), "a pilot with no alliance has none");
        let log = log.lock().unwrap();
        assert_eq!(log.iter().filter(|l| l.starts_with("POST /universe/ids/")).count(), 1);
        assert_eq!(log.iter().filter(|l| l.starts_with("POST /characters/affiliation/")).count(), 1, "ONE affiliation call for the lot");
        assert_eq!(log.iter().filter(|l| l.starts_with("POST /universe/names/")).count(), 1);
        assert_eq!(log.iter().filter(|l| l.starts_with("GET /characters/")).count(), 5);
        let names_call = log.iter().find(|l| l.starts_with("POST /universe/names/")).unwrap();
        assert!(names_call.ends_with("[5001,7000,5002,5000]"), "each corporation and alliance once, in the order they were met: {names_call}");
    }

    #[test]
    fn only_the_first_sixty_pilots_are_asked_for_their_standing_and_the_page_says_so() {
        let (esi, log) = world();
        let r = resolve(&esi, &names(61), &silent).unwrap();
        assert_eq!(r.pilots.len(), 61);
        assert_eq!(r.sec_cap, Some(SEC_CAP));
        assert_eq!(log.lock().unwrap().iter().filter(|l| l.starts_with("GET /characters/")).count(), 60);
        assert!(r.pilots[59].sec.is_some() && r.pilots[60].sec.is_none(), "the sixty-first has none");
        let (esi, _) = world();
        let r = resolve(&esi, &names(60), &silent).unwrap();
        assert_eq!(r.sec_cap, None, "sixty is not over the cap");
        assert!(r.pilots[59].sec.is_some());
    }

    #[test]
    fn names_past_five_hundred_are_not_asked_and_the_page_says_so() {
        let (esi, log) = world();
        let r = resolve(&esi, &names(NAME_CAP + 3), &silent).unwrap();
        assert_eq!((r.asked, r.cut, r.pilots.len()), (NAME_CAP, 3, NAME_CAP));
        let ids = log.lock().unwrap().iter().find(|l| l.starts_with("POST /universe/ids/")).unwrap().clone();
        assert!(ids.contains("Pilot 499") && !ids.contains("Pilot 500"));
        assert_eq!(notes(&r)[0], "3 names past the first 500 were not asked about");
        // exactly five hundred is not over
        let (esi, _) = world();
        assert_eq!(resolve(&esi, &names(NAME_CAP), &silent).unwrap().cut, 0);
    }

    #[test]
    fn no_names_and_no_pilots_are_an_empty_roster_and_ask_nothing_more() {
        let (esi, log) = world();
        let r = resolve(&esi, &[], &silent).unwrap();
        assert!(r.pilots.is_empty() && log.lock().unwrap().is_empty(), "nothing to ask");
        let (esi, log) = esi_none();
        let r = resolve(&esi, &names(3), &silent).unwrap();
        assert!(r.pilots.is_empty());
        assert_eq!((r.asked, notes(&r)), (3, vec!["3 of 3 names are not pilots ESI knows".to_string()]));
        let one = Roster { asked: 3, pilots: vec![pilot("a", None, None, None), pilot("b", None, None, None)], ..Roster::default() };
        assert_eq!(notes(&one), ["1 of 3 names is not a pilot ESI knows"]);
        assert_eq!(log.lock().unwrap().len(), 1, "no pilots: no affiliation, no sheets, no names");
    }

    fn esi_none() -> (Esi, Arc<Mutex<Vec<String>>>) {
        esi(|_, _| ok("{}"), |_| Err("unreachable".into()))
    }

    #[test]
    fn a_failed_names_call_or_affiliation_call_fails_the_roster_and_never_reads_as_nobody() {
        let (e, _) = esi(|_, _| Err("connection refused".into()), |_| Err("no".into()));
        assert!(matches!(resolve(&e, &names(2), &silent), Err(Error::Transport(m)) if m.contains("connection refused")));
        let (e, _) = esi(
            |url, body| {
                if url.ends_with("/universe/ids/") {
                    ok(r#"{"characters":[{"id":1,"name":"Pilot 001"}]}"#)
                } else {
                    let _ = body;
                    Ok(Reply { status: 503, body: r#"{"error":"down"}"#.into(), ..Reply::default() })
                }
            },
            |_| ok("{}"),
        );
        assert!(matches!(resolve(&e, &names(1), &silent), Err(Error::Status { code: 503, .. })));
    }

    #[test]
    fn a_sheet_that_does_not_come_is_counted_and_a_pilot_with_no_status_is_not_a_failure() {
        let (e, _) = esi(
            |url, body| {
                if url.ends_with("/universe/ids/") {
                    ok(r#"{"characters":[{"id":1,"name":"Pilot 001"},{"id":2,"name":"Pilot 002"},{"id":3,"name":"Pilot 003"}]}"#)
                } else if url.ends_with("/characters/affiliation/") {
                    let _ = body;
                    ok(r#"[{"character_id":1,"corporation_id":9},{"character_id":2,"corporation_id":9},{"character_id":3,"corporation_id":9}]"#)
                } else {
                    ok(r#"[{"category":"corporation","id":9,"name":"Nine"}]"#)
                }
            },
            |url| {
                if url.contains("/characters/1/") {
                    ok(r#"{"name":"a","corporation_id":9,"security_status":-2.5}"#)
                } else if url.contains("/characters/2/") {
                    ok(r#"{"name":"b","corporation_id":9}"#)
                } else {
                    Err("timed out".into())
                }
            },
        );
        let r = resolve(&e, &names(3), &silent).unwrap();
        assert_eq!(r.sec_failed, 1);
        assert_eq!(r.pilots.iter().map(|p| p.sec).collect::<Vec<_>>(), [Some(-2.5), None, None]);
        assert_eq!(notes(&r), ["1 security status did not come from ESI"]);
        let r2 = Roster { sec_failed: 2, ..Roster::default() };
        assert_eq!(notes(&r2), ["2 security statuses did not come from ESI"]);
    }

    #[test]
    fn corporations_that_cannot_be_named_stand_in_as_their_numbers_and_the_page_says_so() {
        let (e, _) = esi(
            |url, _| {
                if url.ends_with("/universe/ids/") {
                    ok(r#"{"characters":[{"id":1,"name":"Pilot 001"}]}"#)
                } else if url.ends_with("/characters/affiliation/") {
                    ok(r#"[{"character_id":1,"corporation_id":9,"alliance_id":8}]"#)
                } else {
                    Err("unreachable".into())
                }
            },
            |_| ok(r#"{"name":"a","corporation_id":9,"security_status":1.0}"#),
        );
        let r = resolve(&e, &names(1), &silent).unwrap();
        assert!(r.orgs_unnamed);
        let p = &r.pilots[0];
        assert_eq!((p.corp.as_deref(), p.alliance.as_deref()), (Some("#9"), Some("#8")));
        assert_eq!(notes(&r), ["corporation and alliance names did not come: their numbers are shown"]);
        // one that ESI does not name among the ones it does is its number too
        let (e, _) = esi(
            |url, _| {
                if url.ends_with("/universe/ids/") {
                    ok(r#"{"characters":[{"id":1,"name":"Pilot 001"}]}"#)
                } else if url.ends_with("/characters/affiliation/") {
                    ok(r#"[{"character_id":1,"corporation_id":9,"alliance_id":8}]"#)
                } else {
                    ok(r#"[{"category":"corporation","id":9,"name":"Nine"}]"#)
                }
            },
            |_| ok(r#"{"name":"a","corporation_id":9}"#),
        );
        let r = resolve(&e, &names(1), &silent).unwrap();
        assert!(!r.orgs_unnamed);
        assert_eq!((r.pilots[0].corp.as_deref(), r.pilots[0].alliance.as_deref()), (Some("Nine"), Some("#8")));
    }

    #[test]
    fn a_pilot_with_no_affiliation_has_no_corporation_and_one_name_twice_is_one_pilot() {
        let (e, _) = esi(
            |url, _| {
                if url.ends_with("/universe/ids/") {
                    ok(r#"{"characters":[{"id":1,"name":"Pilot 001"},{"id":2,"name":"Pilot 002"},{"id":1,"name":"PILOT 001"}]}"#)
                } else if url.ends_with("/characters/affiliation/") {
                    ok(r#"[{"character_id":1,"corporation_id":9}]"#)
                } else {
                    ok(r#"[{"category":"corporation","id":9,"name":"Nine"}]"#)
                }
            },
            |_| ok(r#"{"name":"a","corporation_id":9}"#),
        );
        let r = resolve(&e, &names(3), &silent).unwrap();
        assert_eq!(r.pilots.iter().map(|p| (p.id, p.corp.clone())).collect::<Vec<_>>(), [(1, Some("Nine".to_string())), (2, None)]);
        assert_eq!(r.pilots[0].name, "Pilot 001", "the first spelling stands");
    }

    #[test]
    fn the_steps_are_reported_in_order_and_the_sheets_count_up_from_zero_to_the_number_asked() {
        let (e, _) = world();
        let seen = Mutex::new(Vec::new());
        resolve(&e, &names(8), &|s| seen.lock().unwrap().push(s)).unwrap();
        let seen = seen.into_inner().unwrap();
        assert_eq!(seen[0], Step::Names);
        assert_eq!(seen[1], Step::Affiliation);
        assert_eq!(seen[2], Step::Sheets { done: 0, of: 8 });
        assert_eq!(seen.last(), Some(&Step::Orgs));
        let dones: Vec<usize> = seen.iter().filter_map(|s| if let Step::Sheets { done, .. } = s { Some(*done) } else { None }).collect();
        let mut sorted = dones.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..=8).collect::<Vec<_>>(), "every count from 0 to 8 once");
    }

    #[test]
    fn the_sheets_are_asked_at_most_six_at_once() {
        let inside = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let (i2, m2) = (inside.clone(), most.clone());
        let (e, _) = esi(
            |url, body| {
                let v: serde_json::Value = serde_json::from_str(body).unwrap();
                let n = v.as_array().unwrap().len();
                if url.ends_with("/universe/ids/") {
                    let rows: Vec<String> = (0..n).map(|i| format!(r#"{{"id":{},"name":"Pilot {i:03}"}}"#, i + 1)).collect();
                    ok(&format!(r#"{{"characters":[{}]}}"#, rows.join(",")))
                } else if url.ends_with("/characters/affiliation/") {
                    let rows: Vec<String> = (0..n).map(|i| format!(r#"{{"character_id":{},"corporation_id":9}}"#, i + 1)).collect();
                    ok(&format!("[{}]", rows.join(",")))
                } else {
                    ok(r#"[{"category":"corporation","id":9,"name":"Nine"}]"#)
                }
            },
            move |_| {
                let n = i2.fetch_add(1, Atomic::SeqCst) + 1;
                m2.fetch_max(n, Atomic::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(15));
                i2.fetch_sub(1, Atomic::SeqCst);
                ok(r#"{"name":"a","corporation_id":9,"security_status":0.5}"#)
            },
        );
        let r = resolve(&e, &names(30), &silent).unwrap();
        assert!(r.pilots.iter().all(|p| p.sec == Some(0.5)), "every one was asked");
        let most = most.load(Atomic::SeqCst);
        assert_eq!(AT_ONCE, 6, "the feed's own limit");
        assert!(most <= 6, "at most six at once, saw {most}");
        assert!(most > 1, "and they did run side by side, saw {most}");
    }

    #[test]
    fn the_step_never_goes_backwards_and_reads_as_words() {
        assert_eq!(advance(None, Step::Names), Step::Names);
        assert_eq!(advance(Some(Step::Affiliation), Step::Names), Step::Affiliation);
        assert_eq!(advance(Some(Step::Sheets { done: 5, of: 9 }), Step::Sheets { done: 4, of: 9 }), Step::Sheets { done: 5, of: 9 });
        assert_eq!(advance(Some(Step::Sheets { done: 5, of: 9 }), Step::Sheets { done: 6, of: 9 }), Step::Sheets { done: 6, of: 9 });
        assert_eq!(advance(Some(Step::Sheets { done: 9, of: 9 }), Step::Orgs), Step::Orgs);
        assert_eq!(step_text(Step::Sheets { done: 12, of: 60 }), "reading security status, 12 of 60");
        assert_eq!(step_text(Step::Names), "asking ESI who these are");
        assert_eq!(step_text(Step::Affiliation), "asking who they fly with");
        assert_eq!(step_text(Step::Orgs), "naming their corporations and alliances");
    }

    fn pilot(name: &str, corp: Option<&str>, alliance: Option<&str>, sec: Option<f64>) -> Pilot {
        Pilot { id: 1, name: name.into(), corp_id: None, alliance_id: None, corp: corp.map(Into::into), alliance: alliance.map(Into::into), sec }
    }

    #[test]
    fn the_tiles_name_the_biggest_alliance_and_corporation_and_ties_keep_their_order() {
        let p = vec![
            pilot("a", Some("Red"), Some("North"), None),
            pilot("b", Some("Blue"), Some("South"), None),
            pilot("c", Some("Blue"), Some("South"), None),
            pilot("d", Some("Green"), None, None),
            pilot("e", None, None, None),
            pilot("f", Some("Red"), Some("North"), None),
            pilot("g", Some("Blue"), Some("South"), None),
        ];
        let (alliances, corps) = tops(&p);
        assert_eq!(alliances, [("South".to_string(), 3), ("North".to_string(), 2)]);
        assert_eq!(corps, [("Blue".to_string(), 3), ("Red".to_string(), 2), ("Green".to_string(), 1)]);
        let many: Vec<Pilot> = (0..9).map(|i| pilot("x", Some(&format!("C{i}")), None, None)).collect();
        assert_eq!(tops(&many).1.len(), TOP, "six at most");
    }

    #[test]
    fn a_security_status_prints_to_one_decimal_as_the_web_does_and_a_dash_when_there_is_none() {
        assert_eq!(sec_text(Some(-2.4964)), "-2.5");
        assert_eq!(sec_text(Some(5.0)), "5.0");
        assert_eq!(sec_text(Some(0.25)), "0.3", "a tie goes up in magnitude, as toFixed does");
        assert_eq!(sec_text(Some(-0.25)), "-0.3");
        assert_eq!(sec_text(Some(-0.04)), "-0.0");
        assert_eq!(sec_text(None), "-");
        assert_eq!(sec_text(Some(f64::NAN)), "-");
    }

    #[test]
    fn a_click_turns_the_same_column_over_and_starts_another_with_the_order_that_suits_it() {
        let mut o: Order<PilotCol> = Order(Some((PilotCol::Sec, Dir::Down)));
        o.click(PilotCol::Sec, false);
        assert_eq!(o.0, Some((PilotCol::Sec, Dir::Up)));
        o.click(PilotCol::Sec, false);
        assert_eq!(o.0, Some((PilotCol::Sec, Dir::Down)));
        o.click(PilotCol::Corp, PilotCol::Corp.words());
        assert_eq!(o.0, Some((PilotCol::Corp, Dir::Up)), "words start A to Z");
        o.click(PilotCol::Sec, PilotCol::Sec.words());
        assert_eq!(o.0, Some((PilotCol::Sec, Dir::Down)), "numbers start with the most");
        let mut none: Order<ContactCol> = Order(None);
        none.click(ContactCol::Dist, ContactCol::Dist.words());
        assert_eq!(none.0, Some((ContactCol::Dist, Dir::Down)));
        assert_eq!(o.dir_of(PilotCol::Sec), Some(Dir::Down));
        assert_eq!(o.dir_of(PilotCol::Corp), None);
        assert!(PilotCol::Pilot.words() && PilotCol::Corp.words() && PilotCol::Alliance.words() && !PilotCol::Sec.words());
        assert!(ContactCol::Name.words() && ContactCol::Type.words() && !ContactCol::Dist.words());
        assert!(SigCol::Code.words() && SigCol::Site.words() && SigCol::Type.words() && !SigCol::Str.words());
    }

    #[test]
    fn numbers_order_by_value_and_a_missing_one_sinks_last_whichever_way_the_order_runs() {
        use Ordering::{Equal, Greater, Less};
        assert_eq!(cmp_num(Some(1.0), Some(2.0), Dir::Up), Less);
        assert_eq!(cmp_num(Some(1.0), Some(2.0), Dir::Down), Greater);
        assert_eq!(cmp_num(Some(2.0), Some(2.0), Dir::Down), Equal);
        for dir in [Dir::Up, Dir::Down] {
            assert_eq!(cmp_num(None, Some(-9.0), dir), Greater);
            assert_eq!(cmp_num(Some(-9.0), None, dir), Less);
            assert_eq!(cmp_num(None, None, dir), Equal);
            assert_eq!(cmp_num(Some(f64::NAN), Some(1.0), dir), Greater, "not a number is missing");
            assert_eq!(cmp_num(Some(f64::INFINITY), Some(1.0), dir), Greater, "so is infinity");
            assert_eq!(cmp_num(Some(f64::NEG_INFINITY), Some(f64::NAN), dir), Equal);
        }
    }

    #[test]
    fn words_order_without_regard_to_case_and_a_missing_one_sinks_last() {
        use Ordering::{Equal, Greater, Less};
        assert_eq!(cmp_text(Some("apple"), Some("Banana"), Dir::Up), Less, "a before B");
        assert_eq!(cmp_text(Some("apple"), Some("Banana"), Dir::Down), Greater);
        assert_eq!(cmp_text(Some("a"), Some("A"), Dir::Up), Less, "a lower case letter first when only that differs");
        assert_eq!(cmp_text(Some("a"), Some("A"), Dir::Down), Greater);
        assert_eq!(cmp_text(Some("x"), Some("x"), Dir::Up), Equal);
        for dir in [Dir::Up, Dir::Down] {
            assert_eq!(cmp_text(None, Some("z"), dir), Greater);
            assert_eq!(cmp_text(Some("z"), None, dir), Less);
            assert_eq!(cmp_text(None, None, dir), Equal);
        }
    }

    #[test]
    fn the_pilots_order_by_each_column_and_by_none() {
        let p = vec![
            pilot("bea", Some("Zed"), None, Some(-3.0)),
            pilot("Al", Some("alpha"), Some("Ours"), Some(4.0)),
            pilot("cy", None, Some("ours"), None),
            pilot("Di", Some("Mid"), Some("Zeta"), Some(0.5)),
        ];
        let names = |o: Order<PilotCol>| pilot_order(&p, o).into_iter().map(|i| p[i].name.as_str()).collect::<Vec<_>>();
        assert_eq!(names(Order(None)), ["bea", "Al", "cy", "Di"], "no order: as they came");
        assert_eq!(names(Order(Some((PilotCol::Pilot, Dir::Up)))), ["Al", "bea", "cy", "Di"]);
        assert_eq!(names(Order(Some((PilotCol::Pilot, Dir::Down)))), ["Di", "cy", "bea", "Al"]);
        assert_eq!(names(Order(Some((PilotCol::Corp, Dir::Up)))), ["Al", "Di", "bea", "cy"], "no corporation last");
        assert_eq!(names(Order(Some((PilotCol::Corp, Dir::Down)))), ["bea", "Di", "Al", "cy"]);
        assert_eq!(names(Order(Some((PilotCol::Alliance, Dir::Up)))), ["cy", "Al", "Di", "bea"], "ours before Ours, no alliance last");
        assert_eq!(names(Order(Some((PilotCol::Sec, Dir::Down)))), ["Al", "Di", "bea", "cy"]);
        assert_eq!(names(Order(Some((PilotCol::Sec, Dir::Up)))), ["bea", "Di", "Al", "cy"], "no status last in both");
    }

    #[test]
    fn equal_rows_keep_the_order_they_came_in() {
        let p: Vec<Pilot> = ["a", "b", "c", "d"].iter().map(|n| pilot(n, Some("Same"), None, Some(1.0))).collect();
        for col in [PilotCol::Corp, PilotCol::Sec] {
            for dir in [Dir::Up, Dir::Down] {
                assert_eq!(pilot_order(&p, Order(Some((col, dir)))), [0, 1, 2, 3]);
            }
        }
    }

    #[test]
    fn a_distance_is_read_in_metres_whatever_unit_it_came_in() {
        assert_eq!(metres("560 m"), Some(560.0));
        assert_eq!(metres("1,234 km"), Some(1_234_000.0));
        assert_eq!(metres("12.5 AU"), Some(12.5 * AU_IN_METRES));
        assert_eq!(metres("12.5au"), Some(12.5 * AU_IN_METRES));
        assert_eq!(metres("3KM"), Some(3000.0));
        assert_eq!(metres("  7 km "), Some(7000.0));
        assert_eq!(metres("-"), None);
        assert_eq!(metres(""), None);
        assert_eq!(metres("km"), None);
        assert_eq!(metres("12"), None, "no unit, no distance");
        assert_eq!(metres("1.234.567 m"), None);
        assert!(metres("1 AU").unwrap() > metres("1,000,000 km").unwrap(), "an AU is farther than a million km");
        assert!(metres("12 AU").unwrap() > metres("12 km").unwrap(), "where the web ties them");
    }

    #[test]
    fn the_number_a_text_starts_with_is_read_as_parse_float_reads_it() {
        assert_eq!(lead_number("87%"), Some(87.0));
        assert_eq!(lead_number("87.5%"), Some(87.5));
        assert_eq!(lead_number("  12 AU"), Some(12.0));
        assert_eq!(lead_number("-3.25x"), Some(-3.25));
        assert_eq!(lead_number("+4"), Some(4.0));
        assert_eq!(lead_number("7."), Some(7.0));
        assert_eq!(lead_number(".5"), Some(0.5));
        assert_eq!(lead_number("-.5"), Some(-0.5));
        assert_eq!(lead_number("1,234"), Some(1.0), "it stops at the comma");
        assert_eq!(lead_number("abc"), None);
        assert_eq!(lead_number(""), None);
        assert_eq!(lead_number("-"), None);
        assert_eq!(lead_number("."), None);
        assert_eq!(lead_number("+."), None);
    }

    #[test]
    fn contacts_and_signatures_order_by_their_columns_and_by_none() {
        let c = |n: &str, t: &str, d: &str| DscanRow { name: n.into(), type_name: t.into(), distance: d.into() };
        let rows = vec![c("b", "Loki", "5 AU"), c("a", "Rifter", "900 km"), c("c", "Wreck", ""), c("d", "Loki", "1,200 km")];
        let names = |o: Order<ContactCol>| contact_order(&rows, o).into_iter().map(|i| rows[i].name.as_str()).collect::<String>();
        assert_eq!(names(Order(None)), "bacd");
        assert_eq!(names(Order(Some((ContactCol::Name, Dir::Up)))), "abcd");
        assert_eq!(names(Order(Some((ContactCol::Type, Dir::Up)))), "bdac", "Loki twice in the order they came");
        assert_eq!(names(Order(Some((ContactCol::Type, Dir::Down)))), "cabd");
        assert_eq!(names(Order(Some((ContactCol::Dist, Dir::Up)))), "adbc", "nearest first, none last");
        assert_eq!(names(Order(Some((ContactCol::Dist, Dir::Down)))), "bdac", "farthest first, none last");
        let s = |c: &str, n: &str, k: &str, st: &str| evo_intel::SigRow { code: c.into(), name: n.into(), kind: k.into(), strength: st.into() };
        let sigs = vec![
            s("CCC-111", "Mist", "Cosmic", "12.5%"),
            s("AAA-222", "Gas", "Data", ""),
            s("BBB-333", "Ore", "Cosmic", "100.0%"),
            s("DDD-444", "Relic", "Anomaly", "50%"),
        ];
        let codes = |o: Order<SigCol>| sig_order(&sigs, o).into_iter().map(|i| sigs[i].code[..1].to_string()).collect::<String>();
        assert_eq!(codes(Order(None)), "CABD");
        assert_eq!(codes(Order(Some((SigCol::Code, Dir::Up)))), "ABCD");
        assert_eq!(codes(Order(Some((SigCol::Site, Dir::Up)))), "ACBD");
        assert_eq!(codes(Order(Some((SigCol::Type, Dir::Up)))), "DCBA", "Cosmic twice in the order they came");
        assert_eq!(codes(Order(Some((SigCol::Str, Dir::Down)))), "BDCA", "strongest first, none last");
        assert_eq!(codes(Order(Some((SigCol::Str, Dir::Up)))), "CDBA", "weakest first, none last");
    }

    #[test]
    fn the_notes_say_only_what_is_so() {
        assert!(notes(&Roster { asked: 2, pilots: vec![pilot("a", None, None, None), pilot("b", None, None, None)], ..Roster::default() }).is_empty());
        let r =
            Roster { asked: 10, cut: 1, pilots: (0..7).map(|_| pilot("a", None, None, None)).collect(), sec_cap: Some(60), sec_failed: 1, orgs_unnamed: true };
        assert_eq!(
            notes(&r),
            [
                "1 name past the first 500 was not asked about",
                "3 of 10 names are not pilots ESI knows",
                "security status for the first 60 only",
                "1 security status did not come from ESI",
                "corporation and alliance names did not come: their numbers are shown",
            ]
        );
    }
}
