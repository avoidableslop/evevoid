//! evevoid inside xcyOS: the live side of `evo-hooks`. [`Hooks`] holds what runs while the window is open (the one-instance socket, the
//! session-bus worker, the questions asked of xcywm) and turns what arrives into [`Act`]s for the app. [`page`] draws the xcyOS page from a
//! plain [`Snapshot`], so what it shows is the same data a picture test can feed it.
//!
//! Nothing here polls: every input is a thread blocked on a socket or the bus that wakes the window when it has something, and the one timer
//! (the downtime alerts, when switched on) asks for a repaint only at the next moment that matters.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{Context, Sense, Ui, vec2};
use evo_hooks::bus::{Badge, Bus, Event, Note, Req, ServerInfo, Status, Tray};
use evo_hooks::files::{self, Dirs, Installed, Outcome, Presence};
use evo_hooks::instance::{self, Claim, Request};
use evo_hooks::xcywm::{self, Window};
use evo_hooks::{APP_ID, NATIVE_PAGE, bar, manifest};
use evo_theme::C;
use evo_ui::Skin;
use evo_ui::cv::{Cv, r};
use evo_ui::widgets::{self, Tone, galley, label_galley};

pub type WakeCell = Arc<Mutex<Option<Context>>>;

/// what the first thing the process does leaves behind: the claim on being the one evevoid
pub struct Launch {
    primary: Option<instance::Primary>,
    requests: Receiver<Request>,
    cell: WakeCell,
    /// the socket later starts talk to, or why there is none
    pub instance: Result<PathBuf, String>,
}

/// become the one evevoid, or hand `command` to the one that is and say so with `None`
pub fn claim(command: Option<String>) -> Option<Launch> {
    let cell: WakeCell = Arc::default();
    let (tx, requests) = channel();
    let wake = {
        let cell = cell.clone();
        move || {
            if let Some(ctx) = cell.lock().ok().and_then(|g| g.clone()) {
                ctx.request_repaint();
            }
        }
    };
    let Some(dir) = instance::runtime_dir() else {
        return Some(Launch { primary: None, requests, cell, instance: Err("XDG_RUNTIME_DIR is not set".into()) });
    };
    match instance::claim(&dir, &Request { command }, instance::channel(tx, wake)) {
        Claim::Handed => None,
        Claim::First(p) => Some(Launch { primary: Some(p), requests, cell, instance: Ok(dir.join("evevoid.sock")) }),
        Claim::Unavailable(why) => Some(Launch { primary: None, requests, cell, instance: Err(why) }),
    }
}

/// what the app has to do about something that happened
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Open(String),
    Focus,
    Url(String),
    Quit,
}

/// what a button of the page asks for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAct {
    Install,
    Remove,
    Autostart(bool),
    Alerts(bool),
    TestCard,
    TestBadge,
    CopyRule,
    OpenSite,
    Refresh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone4 {
    Ok,
    Warn,
    Err,
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    pub tone: Tone4,
    pub text: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub rows: Vec<Row>,
    pub autostart: bool,
    pub alerts: bool,
    pub notice: Option<String>,
    /// false in pictures and tests: the buttons are drawn but do nothing
    pub live: bool,
}

fn row(name: &'static str, tone: Tone4, text: impl Into<String>, detail: impl Into<String>) -> Row {
    Row { name, tone, text: text.into(), detail: detail.into() }
}

fn tilde(p: &Path) -> String {
    let home = evo_xcy::paths::home();
    match p.strip_prefix(&home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}

fn file_row(name: &'static str, p: Presence, good: &str, path: &Path) -> Row {
    let d = tilde(path);
    match p {
        Presence::Current => row(name, Tone4::Ok, good, d),
        Presence::Absent => row(name, Tone4::Off, "not installed", format!("Install files writes {d}")),
        Presence::Stale => row(name, Tone4::Warn, "an older text of evevoid's is there", format!("Install files brings {d} up to date")),
        Presence::Foreign => row(name, Tone4::Warn, "a file of your own is there, left alone", d),
    }
}

impl Snapshot {
    /// pictures, tests and `--shot`: nothing is asked of the system
    pub fn offline() -> Snapshot {
        let off = |name, text: &str| row(name, Tone4::Off, text, "not asked in this run");
        Snapshot {
            rows: vec![
                off("window", "xcywm is not asked"),
                off("one instance", "no claim made"),
                off("launcher", "not looked at"),
                off("bar widget", "not looked at"),
                off("desktop entry", "not looked at"),
                off("autostart", "not looked at"),
                off("notifications", "the bus is not asked"),
                off("tray", "the bus is not asked"),
                off("dock badge", "the bus is not asked"),
                row("window rule", Tone4::Off, "printed, never installed", "~/.config/xcywm/config.toml is yours"),
            ],
            autostart: false,
            alerts: false,
            notice: None,
            live: false,
        }
    }

    /// a session where everything answers: what the page looks like when xcyOS is all there (for the pictures)
    pub fn sample() -> Snapshot {
        Snapshot {
            rows: vec![
                row("window", Tone4::Ok, "xcywm window #9, Normal, focused", "app_id cx.xcy.evevoid"),
                row("one instance", Tone4::Ok, "this is the running evevoid; later starts and links hand over here", "$XDG_RUNTIME_DIR/evevoid/evevoid.sock"),
                row("launcher", Tone4::Ok, format!("{} actions in xcysh's launcher", manifest::actions().len()), "~/.config/xcywm/integrations/evevoid.json"),
                row("bar widget", Tone4::Ok, "EVE time and the downtime countdown: add x:evevoid in settings → bar", "~/.config/xcywm/scripts/evevoid"),
                row("desktop entry", Tone4::Ok, "pin it in the dock; evevoid:// links open here", "~/.local/share/applications/cx.xcy.evevoid.desktop"),
                row("autostart", Tone4::Off, "off", "Autostart below writes ~/.config/autostart/cx.xcy.evevoid.desktop"),
                row("notifications", Tone4::Ok, "xcysh 0.1.0 answers (spec 1.2)", "org.freedesktop.Notifications"),
                row("tray", Tone4::Ok, "registered as org.kde.StatusNotifierItem-4242-1", "left click shows the window, right click opens the menu"),
                row("dock badge", Tone4::Off, "nothing shown", "Test dock badge sends a count and a progress bar"),
                row("window rule", Tone4::Off, "printed, never installed", "~/.config/xcywm/config.toml is yours"),
            ],
            autostart: false,
            alerts: true,
            notice: Some("the window rule is on the clipboard".into()),
            live: false,
        }
    }
}

// ---- what the downtime alerts want -----------------------------------------------------------------------------------------

/// the card goes out this long before downtime, the dock bar fills over the hour before
const CARD_AT: u64 = 600;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlertPlan {
    /// send the heads-up card now
    pub card: bool,
    /// the dock progress, 0..1, in the last hour; none outside it
    pub badge: Option<f64>,
    /// the day this downtime belongs to (a card is sent once for each)
    pub day: u64,
    /// when the plan next changes, at the earliest
    pub next_in: Duration,
}

pub fn alert_plan(now: u64, card_sent_for: Option<u64>) -> AlertPlan {
    let until = bar::secs_to_downtime(now);
    let day = (now + until) / 86_400;
    let card = until > 0 && until <= CARD_AT && card_sent_for != Some(day);
    let badge = (until > 0 && until <= bar::WARN_SECS).then(|| 1.0 - until as f64 / bar::WARN_SECS as f64);
    let next = if until > bar::WARN_SECS {
        until - bar::WARN_SECS
    } else if until > CARD_AT {
        (until - CARD_AT).min(60)
    } else {
        60
    };
    AlertPlan { card, badge, day, next_in: Duration::from_secs(next.max(1)) }
}

// ---- the file of the person's two switches ------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    /// the downtime card and the dock countdown; off until asked for
    pub alerts: bool,
}

impl Prefs {
    fn path() -> PathBuf {
        evo_xcy::paths::own_dir().join("hooks.json")
    }
    pub fn parse(text: &str) -> Prefs {
        let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
        Prefs { alerts: v.get("alerts").and_then(serde_json::Value::as_bool).unwrap_or(false) }
    }
    pub fn text(&self) -> String {
        serde_json::json!({ "alerts": self.alerts }).to_string() + "\n"
    }
    fn load() -> Prefs {
        std::fs::read_to_string(Prefs::path()).map(|t| Prefs::parse(&t)).unwrap_or_default()
    }
    fn save(&self) -> std::io::Result<()> {
        evo_xcy::paths::write_atomic(&Prefs::path(), &self.text())
    }
}

// ---- the live hooks -------------------------------------------------------------------------------------------------------

pub struct Hooks {
    launch: Launch,
    bus: Bus,
    ctx: Context,
    dirs: Dirs,
    status: Option<Status>,
    tray: Option<Tray>,
    card: Option<Result<u32, String>>,
    window: Option<Result<Option<Window>, String>>,
    win_tx: Sender<Result<Option<Window>, String>>,
    win_rx: Receiver<Result<Option<Window>, String>>,
    installed: Installed,
    prefs: Prefs,
    card_sent_for: Option<u64>,
    badge_shown: bool,
    test_badge_until: Option<Instant>,
    notice: Option<String>,
}

impl Hooks {
    pub fn new(ctx: &Context, launch: Launch) -> Hooks {
        if let Ok(mut g) = launch.cell.lock() {
            *g = Some(ctx.clone());
        }
        let wake: evo_hooks::bus::Wake = {
            let c = ctx.clone();
            Arc::new(move || c.request_repaint())
        };
        let (win_tx, win_rx) = channel();
        let dirs = Dirs::from_env();
        let mut h = Hooks {
            installed: files::status(&dirs),
            launch,
            bus: Bus::start(None, wake),
            ctx: ctx.clone(),
            dirs,
            status: None,
            tray: None,
            card: None,
            window: None,
            win_tx,
            win_rx,
            prefs: Prefs::load(),
            card_sent_for: None,
            badge_shown: false,
            test_badge_until: None,
            notice: None,
        };
        h.bus.send(Req::Tooltip("daily downtime 11:00 UTC".into()));
        h.refresh();
        h
    }

    /// ask the bus and xcywm again (both answer later, on their own threads) and read the files
    pub fn refresh(&mut self) {
        self.installed = files::status(&self.dirs);
        self.bus.send(Req::Probe);
        let (tx, ctx) = (self.win_tx.clone(), self.ctx.clone());
        let _ = std::thread::Builder::new().name("xcywm-ask".into()).spawn(move || {
            let _ = tx.send(xcywm::own_window());
            ctx.request_repaint();
        });
    }

    /// everything that arrived since the last frame, as things for the app to do
    pub fn poll(&mut self) -> Vec<Act> {
        let mut acts = vec![];
        while let Ok(r) = self.launch.requests.try_recv() {
            if let Some(c) = r.command {
                acts.push(Act::Open(c));
            }
            acts.push(Act::Focus);
        }
        while let Ok(e) = self.bus.events.try_recv() {
            match e {
                Event::Open(c) => acts.extend([Act::Open(c), Act::Focus]),
                Event::Show => acts.push(Act::Focus),
                Event::Url(u) => acts.push(Act::Url(u)),
                Event::Quit => acts.push(Act::Quit),
                Event::Status(s) => self.status = Some(*s),
                Event::Tray(t) => self.tray = Some(t),
                Event::Notified(r) => self.card = Some(r),
                Event::Action { key, .. } if key == "default" => acts.push(Act::Focus),
                Event::Action { .. } | Event::Closed { .. } => {}
            }
        }
        while let Ok(w) = self.win_rx.try_recv() {
            self.window = Some(w);
        }
        self.timers();
        acts
    }

    /// the test badge's end and the downtime alerts: each asks for the next repaint it needs and no more
    fn timers(&mut self) {
        let now = Instant::now();
        let unix = bar::now_unix();
        if let Some(end) = self.test_badge_until {
            if now >= end {
                self.test_badge_until = None;
                self.bus.send(Req::Badge(None));
                self.badge_shown = false;
            } else {
                self.ctx.request_repaint_after(end - now);
            }
        }
        if self.prefs.alerts && self.test_badge_until.is_none() {
            let plan = alert_plan(unix, self.card_sent_for);
            if plan.card {
                self.card_sent_for = Some(plan.day);
                let mut n = Note::new("Downtime in 10 minutes", "Tranquility goes down at 11:00 UTC.");
                n.actions = vec![("default".into(), "Open evevoid".into())];
                self.bus.send(Req::Notify(n));
            }
            match plan.badge {
                Some(p) => {
                    self.bus.send(Req::Badge(Some(Badge { count: None, progress: Some(p) })));
                    self.badge_shown = true;
                }
                None if self.badge_shown => {
                    self.bus.send(Req::Badge(None));
                    self.badge_shown = false;
                }
                None => {}
            }
            self.ctx.request_repaint_after(plan.next_in);
        } else if self.badge_shown && self.test_badge_until.is_none() {
            self.bus.send(Req::Badge(None));
            self.badge_shown = false;
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let d = &self.dirs;
        let inst = &self.installed;
        let window = match &self.window {
            None => row("window", Tone4::Off, "asking xcywm…", ""),
            Some(Ok(Some(w))) => {
                row("window", Tone4::Ok, format!("xcywm window #{}, {}{}", w.id, w.mode, if w.focused { ", focused" } else { "" }), format!("app_id {APP_ID}"))
            }
            Some(Ok(None)) => row("window", Tone4::Warn, "xcywm does not list this window", format!("app_id {APP_ID}")),
            Some(Err(e)) => row("window", Tone4::Warn, "xcywm did not answer: window rules and focus need an oxcyde session", e.clone()),
        };
        let one = match &self.launch.instance {
            Ok(p) if self.launch.primary.is_some() => {
                row("one instance", Tone4::Ok, "this is the running evevoid; later starts and links hand over here", tilde(p))
            }
            Ok(_) => row("one instance", Tone4::Warn, "not the first evevoid", ""),
            Err(e) => row("one instance", Tone4::Warn, "no claim: two windows are possible", e.clone()),
        };
        let notifications = match self.status.as_ref().map(|s| &s.server) {
            None => row("notifications", Tone4::Off, "asking the bus…", ""),
            Some(Ok(ServerInfo { name, version, spec, .. })) => {
                row("notifications", Tone4::Ok, format!("{name} {version} answers (spec {spec})"), "org.freedesktop.Notifications")
            }
            Some(Err(e)) => row("notifications", Tone4::Warn, "no notification server answered", e.clone()),
        };
        let tray = match self.tray.as_ref().or(self.status.as_ref().map(|s| &s.tray)) {
            None => row("tray", Tone4::Off, "asking the bus…", ""),
            Some(Tray::Registered(s)) => row("tray", Tone4::Ok, format!("registered as {s}"), "left click shows the window, right click opens the menu"),
            Some(Tray::NoWatcher) => row("tray", Tone4::Warn, "no StatusNotifierWatcher on the bus", "it registers by itself when xcysh's tray appears"),
            Some(Tray::Failed(e)) => row("tray", Tone4::Err, "the watcher refused", e.clone()),
        };
        let badge = match self.status.as_ref().and_then(|s| s.badge) {
            Some(b) => row(
                "dock badge",
                Tone4::Ok,
                format!("showing {}{}", b.count.map_or(String::new(), |c| format!("{c} ")), b.progress.map_or(String::new(), |p| format!("{:.0}%", p * 100.0))),
                "com.canonical.Unity.LauncherEntry",
            ),
            None => row("dock badge", Tone4::Off, "nothing shown", "Test dock badge sends a count and a progress bar"),
        };
        let card = match &self.card {
            Some(Err(e)) => Some(format!("the test card failed: {e}")),
            _ => None,
        };
        Snapshot {
            rows: vec![
                window,
                one,
                file_row("launcher", inst.manifest, &format!("{} actions in xcysh's launcher", manifest::actions().len()), &d.manifest()),
                file_row("bar widget", inst.script, "EVE time and the downtime countdown: add x:evevoid in settings → bar", &d.script()),
                file_row("desktop entry", inst.desktop, "pin it in the dock; evevoid:// links open here", &d.desktop()),
                match inst.autostart {
                    Presence::Absent => row("autostart", Tone4::Off, "off", format!("Autostart writes {}", tilde(&d.autostart()))),
                    p => file_row("autostart", p, "starts with the session", &d.autostart()),
                },
                notifications,
                tray,
                badge,
                row("window rule", Tone4::Off, "printed, never installed", "~/.config/xcywm/config.toml is yours"),
            ],
            autostart: inst.autostart == Presence::Current,
            alerts: self.prefs.alerts,
            notice: card.or_else(|| self.notice.clone()),
            live: true,
        }
    }

    /// what a button of the page does
    pub fn act(&mut self, a: PageAct) -> Vec<Act> {
        let mut out = vec![];
        let say = |report: std::io::Result<files::Report>| match report {
            Ok(r) => {
                let n = |o: Outcome| r.iter().filter(|(_, x)| *x == o).count();
                format!(
                    "{} written, {} unchanged, {} removed, {} of your own left alone",
                    n(Outcome::Written),
                    n(Outcome::Unchanged),
                    n(Outcome::Removed),
                    n(Outcome::Kept)
                )
            }
            Err(e) => format!("could not write: {e}"),
        };
        match a {
            PageAct::Install => self.notice = Some(say(files::install(&self.dirs, false, &files::exec_command()))),
            PageAct::Remove => self.notice = Some(say(files::remove(&self.dirs))),
            PageAct::Autostart(on) => {
                self.notice = Some(match files::set_autostart(&self.dirs, on, &files::exec_command()) {
                    Ok(_) => if on { "autostart is on" } else { "autostart is off" }.to_string(),
                    Err(e) => format!("could not change autostart: {e}"),
                });
            }
            PageAct::Alerts(on) => {
                self.prefs.alerts = on;
                if let Err(e) = self.prefs.save() {
                    self.notice = Some(format!("could not save the switch: {e}"));
                }
                self.ctx.request_repaint();
            }
            PageAct::TestCard => {
                let mut n = Note::new("evevoid test card", "If you can read this, xcysh shows evevoid's notifications. Click it to open evevoid.");
                n.actions = vec![("default".into(), "Open evevoid".into())];
                self.bus.send(Req::Notify(n));
                self.notice = Some("a test card was sent".into());
            }
            PageAct::TestBadge => {
                self.bus.send(Req::Badge(Some(Badge { count: Some(3), progress: Some(0.4) })));
                self.badge_shown = true;
                self.test_badge_until = Some(Instant::now() + Duration::from_secs(6));
                self.notice = Some("a test badge is on the dock icon for six seconds".into());
                self.ctx.request_repaint_after(Duration::from_secs(6));
            }
            PageAct::CopyRule => {
                self.ctx.copy_text(files::WINDOW_RULE.to_string());
                self.notice = Some("the window rule is on the clipboard: paste it into ~/.config/xcywm/config.toml".into());
            }
            PageAct::OpenSite => out.push(Act::Url(NATIVE_PAGE.into())),
            PageAct::Refresh => {}
        }
        self.refresh();
        out
    }
}

// ---- the page -------------------------------------------------------------------------------------------------------------

fn marker(t: &evo_theme::Theme, tone: Tone4) -> C {
    match tone {
        Tone4::Ok => t.ok,
        Tone4::Warn => t.warn,
        Tone4::Err => t.err,
        Tone4::Off => t.text_faint,
    }
}

/// the xcyOS page: one row for each hook, then the buttons
pub fn page(ui: &mut Ui, s: &Snapshot) -> Option<PageAct> {
    let sk = Skin::get(ui.ctx());
    let t = sk.look.theme;
    let mut act = None;
    ui.spacing_mut().item_spacing.y = 12.0;
    widgets::panel(ui, true, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        let g = label_galley(ui, &sk, "XCYOS", t.accent_text());
        widgets::text(&mut cv, g, rect.min.x, rect.min.y);
        let g = galley(ui, "Integration", &sk.faces.head, t.text);
        widgets::text(&mut cv, g, rect.min.x, rect.min.y + 20.0);
        let g = galley(ui, "launcher, bar, tray, notifications, dock, window and one instance: each hook, and whether it is live", &sk.faces.small, t.text_dim);
        widgets::text(&mut cv, g, rect.min.x, rect.min.y + 48.0);
        ui.painter().add(cv.finish());
    });
    widgets::panel(ui, false, |ui| {
        widgets::section(ui, "hooks");
        for row in &s.rows {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
            let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
            cv.fill(r(rect.min.x, rect.min.y + 8.0, 6.0, 6.0), marker(&t, row.tone));
            let g = label_galley(ui, &sk, row.name, t.accent_text());
            widgets::text(&mut cv, g, rect.min.x + 16.0, rect.min.y + 2.0);
            let g = galley(ui, &cut(&row.text, 120), &sk.faces.body, t.text);
            widgets::text(&mut cv, g, rect.min.x + 150.0, rect.min.y + 2.0);
            if !row.detail.is_empty() {
                let g = galley(ui, &cut(&row.detail, 130), &sk.faces.small, t.text_faint);
                widgets::text(&mut cv, g, rect.min.x + 150.0, rect.min.y + 24.0);
            }
            cv.fill(r(rect.min.x, rect.max.y - 1.0, rect.width(), 1.0), t.border.lerp(t.panel, 0.5));
            ui.painter().add(cv.finish());
        }
    });
    widgets::panel(ui, false, |ui| {
        widgets::section(ui, "do");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (label, tone, a) in [
                ("Install files", Tone::Primary, PageAct::Install),
                ("Remove files", Tone::Plain, PageAct::Remove),
                ("Test notification", Tone::Plain, PageAct::TestCard),
                ("Test dock badge", Tone::Plain, PageAct::TestBadge),
                ("Copy window rule", Tone::Plain, PageAct::CopyRule),
                ("Progress on eve.xcy.cx", Tone::Ghost, PageAct::OpenSite),
                ("Refresh", Tone::Ghost, PageAct::Refresh),
            ] {
                if widgets::button(ui, label, tone, false, true).clicked() {
                    act = Some(a);
                }
            }
        });
        let mut on = s.autostart;
        if widgets::toggle(
            ui,
            &mut on,
            "Start with the session",
            "an XDG autostart entry for xcy session autostart; xcywm's own autostart list is yours to edit",
        )
        .changed()
        {
            act = Some(PageAct::Autostart(on));
        }
        let mut al = s.alerts;
        if widgets::toggle(ui, &mut al, "Downtime alerts", "a card ten minutes before 11:00 UTC and a countdown bar on the dock icon in the last hour")
            .changed()
        {
            act = Some(PageAct::Alerts(al));
        }
        if let Some(n) = &s.notice {
            ui.add_space(4.0);
            let g = galley(ui, &cut(n, 140), &sk.faces.small, t.text_dim);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
            let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
            widgets::text(&mut cv, g, rect.min.x, rect.min.y);
            ui.painter().add(cv.finish());
        }
    });
    act.filter(|_| s.live)
}

fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { format!("{}…", s.chars().take(max - 1).collect::<String>()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_798_243_200; // a midnight UTC

    #[test]
    fn the_alert_plan_follows_the_clock_to_downtime() {
        let at = |h: u64, m: u64, s: u64| alert_plan(T0 + h * 3600 + m * 60 + s, None);
        // far from downtime: nothing, and a wake at the start of the last hour
        let p = at(3, 0, 0);
        assert!(!p.card && p.badge.is_none());
        assert_eq!(p.next_in, Duration::from_secs(7 * 3600), "10:00 is 7 hours away");
        // the last hour: a bar, no card yet, a wake each minute and one at the card's moment
        let p = at(10, 0, 0);
        assert_eq!(p.badge, Some(0.0));
        assert!(!p.card);
        assert_eq!(p.next_in, Duration::from_secs(60));
        let p = at(10, 30, 0);
        assert!((p.badge.unwrap() - 0.5).abs() < 1e-9);
        let p = at(10, 49, 30);
        assert_eq!(p.next_in, Duration::from_secs(30), "the card is due in 30 s: do not sleep past it");
        // ten minutes out: the card, once for this day's downtime
        let p = at(10, 50, 0);
        assert!(p.card);
        assert!(!alert_plan(T0 + 10 * 3600 + 50 * 60, Some(p.day)).card, "a card already sent for this downtime is not sent again");
        assert!(alert_plan(T0 + 86_400 + 10 * 3600 + 50 * 60, Some(p.day)).card, "tomorrow's downtime gets its own");
        // at 11:00 itself and after it: the bar is gone and no card
        let p = at(11, 0, 0);
        assert!(!p.card && p.badge.is_none());
        let p = at(11, 0, 1);
        assert!(!p.card && p.badge.is_none());
        assert_eq!(p.next_in, Duration::from_secs(23 * 3600 - 1), "the next last-hour starts at 10:00 tomorrow");
    }

    #[test]
    fn the_switches_file_survives_junk() {
        assert_eq!(Prefs::parse(&Prefs { alerts: true }.text()), Prefs { alerts: true });
        assert_eq!(Prefs::parse(&Prefs::default().text()), Prefs { alerts: false });
        for junk in ["", "not json", "[]", "{\"alerts\":\"yes\"}", "{\"alerts\":null}", "\u{0}"] {
            assert_eq!(Prefs::parse(junk), Prefs::default(), "{junk:?}");
        }
    }

    #[test]
    fn the_offline_page_asks_nothing_and_the_sample_is_all_there() {
        assert!(!Snapshot::offline().live && !Snapshot::sample().live);
        assert_eq!(Snapshot::offline().rows.len(), Snapshot::sample().rows.len());
        assert!(Snapshot::offline().rows.iter().all(|r| r.tone == Tone4::Off));
        let names: Vec<&str> = Snapshot::sample().rows.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            ["window", "one instance", "launcher", "bar widget", "desktop entry", "autostart", "notifications", "tray", "dock badge", "window rule"]
        );
    }
}
