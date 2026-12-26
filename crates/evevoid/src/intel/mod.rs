//! The intel desk: paste what the game gives you and read who is there. `INTEL` opens it.
//!
//! Three kinds of paste are told apart by their look (`evo-intel`, replayed against eve's own parsers): a **local** member list becomes a
//! roster (each pilot's corporation, alliance and security status, read from ESI's public routes), a **directional scan** becomes a contact
//! table with a count of what is there by kind, and a **probe scan** becomes a list of signatures. The parsing never leaves this machine;
//! only a local's names go to ESI, and nothing is stored.
//!
//! Not here: the zKillboard danger check on a local, the war boards and the dotlan feed under the paste box on the web page, pilot lookups
//! (`WHO`), portraits, and dropping a file on the box. A web page that needs them is one command away.

pub mod model;
mod view;

use std::sync::{Arc, Mutex, MutexGuard};

use egui::Ui;
use evo_intel::{DscanRow, Paste, SigRow, by_type, parse_dscan, parse_local, parse_sigs, sniff_paste};

use crate::desk::feed::Feed;
use crate::grid::{Dir, Order};
use model::{ContactCol, PilotCol, Roster, SigCol, Step};
use view::{PasteLine, Press};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// where a roster stands: not asked for, being asked for, or answered
enum Phase {
    Idle,
    Working(Step),
    Done(Result<Roster, String>),
}

/// what the page says when there is nothing to show
const HINT: &str = "paste intel above: a local gets each pilot's corporation, alliance and security status, a d-scan gets a contact table, \
a probe scan gets a list of signatures";

pub struct Desk {
    text: String,
    /// what the last check took the paste for
    kind: Option<Paste>,
    phase: Arc<Mutex<Phase>>,
    roster: Option<Roster>,
    dscan: Vec<DscanRow>,
    kinds: Vec<(String, usize)>,
    sigs: Vec<SigRow>,
    /// why the last check made nothing
    err: String,
    pilot_order: Order<PilotCol>,
    contact_order: Order<ContactCol>,
    sig_order: Order<SigCol>,
    /// the rows of each table in the order they are shown in, made again when the rows or the order change
    pilot_at: Vec<usize>,
    contact_at: Vec<usize>,
    sig_at: Vec<usize>,
    dirty: bool,
    /// how many times the tables were put in order
    arranged: u32,
}

impl Default for Desk {
    fn default() -> Desk {
        Desk::new()
    }
}

impl Desk {
    pub fn new() -> Desk {
        Desk {
            text: String::new(),
            kind: None,
            phase: Arc::new(Mutex::new(Phase::Idle)),
            roster: None,
            dscan: Vec::new(),
            kinds: Vec::new(),
            sigs: Vec::new(),
            err: String::new(),
            // the web's table starts on security status, highest first
            pilot_order: Order(Some((PilotCol::Sec, Dir::Down))),
            contact_order: Order(None),
            sig_order: Order(None),
            pilot_at: Vec::new(),
            contact_at: Vec::new(),
            sig_at: Vec::new(),
            dirty: false,
            arranged: 0,
        }
    }

    /// how many times the tables were put in order: once for each paste and each click on a header, not once a frame (for tests)
    pub fn arranged(&self) -> u32 {
        self.arranged
    }

    /// what is in the paste box (for tests)
    pub fn text(&self) -> &str {
        &self.text
    }

    /// put text in the paste box, as a paste would (for tests)
    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
    }

    /// the roster the last check made (for tests)
    pub fn roster(&self) -> Option<&Roster> {
        self.roster.as_ref()
    }

    /// the contacts and the signatures the last check read (for tests)
    pub fn scan(&self) -> (&[DscanRow], &[SigRow]) {
        (&self.dscan, &self.sigs)
    }

    /// what the last check took the paste for (for tests)
    pub fn kind(&self) -> Option<Paste> {
        self.kind
    }

    /// why the last check made nothing (for tests)
    pub fn error(&self) -> &str {
        &self.err
    }

    pub fn orders(&self) -> (Order<PilotCol>, Order<ContactCol>, Order<SigCol>) {
        (self.pilot_order, self.contact_order, self.sig_order)
    }

    fn waiting(&self) -> Option<Step> {
        match &*lock(&self.phase) {
            Phase::Working(s) => Some(*s),
            _ => None,
        }
    }

    /// take an answer that has come in
    fn collect(&mut self) {
        let done = {
            let mut p = lock(&self.phase);
            if matches!(*p, Phase::Done(_)) { std::mem::replace(&mut *p, Phase::Idle) } else { Phase::Idle }
        };
        if let Phase::Done(r) = done {
            match r {
                Ok(roster) => self.roster = Some(roster),
                Err(e) => self.err = format!("resolve failed — {e}"),
            }
            self.dirty = true;
        }
    }

    fn clear(&mut self) {
        self.text.clear();
        self.kind = None;
        self.roster = None;
        self.dscan.clear();
        self.kinds.clear();
        self.sigs.clear();
        self.err.clear();
        self.dirty = true;
    }

    /// read the paste: a scan is read here and now, a local goes to ESI on a thread of its own
    fn check(&mut self, feed: &Feed) {
        let kind = sniff_paste(&self.text);
        self.clear_results();
        self.kind = Some(kind);
        match kind {
            Paste::Local => {
                let names = parse_local(&self.text);
                if names.is_empty() {
                    self.roster = Some(Roster::default());
                } else {
                    *lock(&self.phase) = Phase::Working(Step::Names);
                    let phase = self.phase.clone();
                    let started = feed.run(move |esi, poke| {
                        let step = |s: Step| {
                            let mut p = lock(&phase);
                            let now = if let Phase::Working(c) = &*p { Some(*c) } else { None };
                            *p = Phase::Working(model::advance(now, s));
                            drop(p);
                            poke();
                        };
                        let out = model::resolve(esi, &names, &step).map_err(|e| e.to_string());
                        *lock(&phase) = Phase::Done(out);
                    });
                    if let Err(e) = started {
                        *lock(&self.phase) = Phase::Idle;
                        self.err = format!("resolve failed — {e}");
                    }
                }
            }
            Paste::Dscan => {
                self.dscan = parse_dscan(&self.text);
                self.kinds = by_type(&self.dscan);
            }
            Paste::Sigs => self.sigs = parse_sigs(&self.text),
            Paste::Unknown => {}
        }
        self.dirty = true;
    }

    fn clear_results(&mut self) {
        self.roster = None;
        self.dscan.clear();
        self.kinds.clear();
        self.sigs.clear();
        self.err.clear();
    }

    fn arrange(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.arranged += 1;
        let pilots = self.roster.as_ref().map_or(&[][..], |r| &r.pilots[..]);
        self.pilot_at = model::pilot_order(pilots, self.pilot_order);
        self.contact_at = model::contact_order(&self.dscan, self.contact_order);
        self.sig_at = model::sig_order(&self.sigs, self.sig_order);
    }

    /// the line that stands where results would be, when there are none
    fn nothing(&self) -> (String, bool) {
        if !self.err.is_empty() {
            return (self.err.clone(), true);
        }
        if self.waiting().is_some() {
            return (
                "a local of a few dozen takes a few seconds: ESI is asked about every pilot, and for the first sixty their standing, six at a time".into(),
                false,
            );
        }
        match (self.kind, &self.roster) {
            (Some(Paste::Unknown), _) => ("that is not a local list, a d-scan or a probe scan: paste one of those".into(), true),
            (Some(Paste::Dscan), _) => ("no rows could be read from that d-scan".into(), true),
            (Some(Paste::Sigs), _) => ("no signatures could be read from that probe scan".into(), true),
            (Some(Paste::Local), Some(r)) if r.asked > 0 => (format!("none of the {} names is a pilot ESI knows", r.asked), true),
            (Some(Paste::Local), Some(_)) => ("no pilot names could be read from that paste".into(), true),
            _ => (HINT.into(), false),
        }
    }

    /// the page of `INTEL`; the words after the code are not used (what to look at is pasted)
    pub fn show(&mut self, ui: &mut Ui, feed: &Feed, _arg: &str) {
        self.collect();
        ui.spacing_mut().item_spacing.y = 12.0;
        let waiting = self.waiting().map(model::step_text);
        let sniffed = self.kind.filter(|k| *k != Paste::Unknown).map_or("", Paste::id);
        let line = PasteLine { sniffed, waiting: waiting.as_deref() };
        let id = egui::Id::unique("intel-paste");
        let press = {
            let text = &mut self.text;
            evo_ui::widgets::panel(ui, true, |ui| view::paste(ui, id, text, &line))
        };
        match press {
            Press::Check => self.check(feed),
            Press::Clear => self.clear(),
            Press::Nothing => {}
        }
        self.arrange();

        let mut clicked = false;
        if self.roster.as_ref().is_some_and(|r| !r.pilots.is_empty()) {
            let roster = self.roster.as_ref().expect("checked");
            view::tiles(ui, &roster.pilots);
            if let Some(c) = view::pilots(ui, roster, &self.pilot_at, self.pilot_order) {
                self.pilot_order.click(c, c.words());
                clicked = true;
            }
        } else if !self.dscan.is_empty() {
            if let Some(c) = view::dscan(ui, &self.dscan, &self.kinds, &self.contact_at, self.contact_order) {
                self.contact_order.click(c, c.words());
                clicked = true;
            }
        } else if !self.sigs.is_empty() {
            if let Some(c) = view::sigs(ui, &self.sigs, &self.sig_at, self.sig_order) {
                self.sig_order.click(c, c.words());
                clicked = true;
            }
        } else {
            let (line, bad) = self.nothing();
            view::empty(ui, &line, bad);
        }
        if clicked {
            self.dirty = true;
        }
    }
}
